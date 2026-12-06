//! Dibujo por software (tiny-skia) con letras vectoriales: Segoe UI del sistema y Material Icons.

use ab_glyph::{Font, FontVec, GlyphId, OutlineCurve, Point};
use std::collections::HashMap;
use tiny_skia::{FillRule, FilterQuality, LineCap, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

pub type Rgba = [u8; 4];
pub const NORMAL: u8 = 0;
pub const NEGRITA: u8 = 1;
pub const ICONOS: u8 = 2;
/// Consolas, para los registros.
pub const MONO: u8 = 3;
const K: f32 = 0.552_284_8;

pub struct Fuentes {
    fuentes: [FontVec; 3],
    /// Consolas: solo la usa la ventana de registros, así que se carga la primera vez que se abre.
    mono: std::sync::OnceLock<FontVec>,
    cache: HashMap<(u8, u16), Option<Path>>,
}

impl Fuentes {
    pub fn cargar() -> Self {
        let sistema = |n: &str| FontVec::try_from_vec(std::fs::read(format!(r"C:\Windows\Fonts\{n}")).unwrap_or_default()).ok();
        let iconos = FontVec::try_from_vec(include_bytes!("../assets/MaterialIconsRound-Regular.otf").to_vec()).expect("iconos");
        let normal = sistema("segoeui.ttf").expect("Segoe UI");
        let negrita = sistema("seguisb.ttf").or_else(|| sistema("segoeuib.ttf")).expect("Segoe UI Semibold");
        Self { fuentes: [normal, negrita, iconos], mono: std::sync::OnceLock::new(), cache: HashMap::new() }
    }

    fn fuente(&self, f: u8) -> &FontVec {
        if f != MONO {
            return &self.fuentes[f as usize];
        }
        self.mono.get_or_init(|| {
            let leer = |n: &str| FontVec::try_from_vec(std::fs::read(format!(r"C:\Windows\Fonts\{n}")).unwrap_or_default()).ok();
            leer("consola.ttf").or_else(|| leer("cour.ttf")).or_else(|| leer("segoeui.ttf")).expect("fuente para los registros")
        })
    }

    fn escala(&self, f: u8, tam: f32) -> f32 {
        tam / self.fuente(f).units_per_em().unwrap_or(1000.0)
    }

    pub fn ancho(&self, f: u8, tam: f32, s: &str) -> f32 {
        let ft = &self.fuente(f);
        let k = self.escala(f, tam);
        let mut w = 0.0;
        let mut previo: Option<GlyphId> = None;
        for c in s.chars() {
            let id = ft.glyph_id(c);
            if let Some(p) = previo {
                w += ft.kern_unscaled(p, id) * k;
            }
            w += ft.h_advance_unscaled(id) * k;
            previo = Some(id);
        }
        w
    }

    /// Contorno del glifo en unidades de la fuente (y hacia arriba), guardado para no rehacerlo.
    fn contorno(&mut self, f: u8, id: GlyphId) -> Option<Path> {
        if let Some(p) = self.cache.get(&(f, id.0)) {
            return p.clone();
        }
        let camino = self.fuente(f).outline(id).and_then(|o| {
            let mut pb = PathBuilder::new();
            let mut fin: Option<Point> = None;
            for c in &o.curves {
                let (ini, ult) = match *c {
                    OutlineCurve::Line(a, b) => (a, b),
                    OutlineCurve::Quad(a, _, c) => (a, c),
                    OutlineCurve::Cubic(a, _, _, d) => (a, d),
                };
                if fin.is_none_or(|f| (f.x - ini.x).abs() > 0.01 || (f.y - ini.y).abs() > 0.01) {
                    if fin.is_some() {
                        pb.close();
                    }
                    pb.move_to(ini.x, ini.y);
                }
                match *c {
                    OutlineCurve::Line(_, b) => pb.line_to(b.x, b.y),
                    OutlineCurve::Quad(_, b, c) => pb.quad_to(b.x, b.y, c.x, c.y),
                    OutlineCurve::Cubic(_, b, c, d) => pb.cubic_to(b.x, b.y, c.x, c.y, d.x, d.y),
                }
                fin = Some(ult);
            }
            pb.close();
            pb.finish()
        });
        self.cache.insert((f, id.0), camino.clone());
        camino
    }

    /// Parte un texto en líneas que quepan en `ancho`.
    pub fn envolver(&self, f: u8, tam: f32, s: &str, ancho: f32) -> Vec<String> {
        let mut lineas = vec![];
        let mut actual = String::new();
        for palabra in s.split_whitespace() {
            let prueba = if actual.is_empty() { palabra.to_string() } else { format!("{actual} {palabra}") };
            if self.ancho(f, tam, &prueba) > ancho && !actual.is_empty() {
                lineas.push(std::mem::replace(&mut actual, palabra.to_string()));
            } else {
                actual = prueba;
            }
        }
        if !actual.is_empty() {
            lineas.push(actual);
        }
        lineas
    }
}

/// Pinta en coordenadas lógicas; sin lienzo solo mide (para saber la altura de la tarjeta).
pub struct Pintor<'a> {
    pub lienzo: Option<&'a mut Pixmap>,
    pub mascara: Option<&'a Mask>,
    pub fuentes: &'a mut Fuentes,
    pub escala: f32,
    /// Opacidad del contenido (se desvanece al abrir y cerrar).
    pub alfa: f32,
}

impl Pintor<'_> {
    fn pintura(&self, c: Rgba) -> Paint<'static> {
        let mut p = Paint::default();
        p.anti_alias = true;
        p.set_color_rgba8(c[0], c[1], c[2], (c[3] as f32 * self.alfa.clamp(0.0, 1.0)) as u8);
        p
    }

    pub fn llenar(&mut self, camino: &Path, c: Rgba) {
        let (p, t, m) = (self.pintura(c), Transform::from_scale(self.escala, self.escala), self.mascara);
        if let Some(l) = self.lienzo.as_deref_mut() {
            l.fill_path(camino, &p, FillRule::Winding, t, m);
        }
    }

    pub fn trazo(&mut self, camino: &Path, grosor: f32, c: Rgba) {
        let (p, t, m) = (self.pintura(c), Transform::from_scale(self.escala, self.escala), self.mascara);
        let s = Stroke { width: grosor, line_cap: LineCap::Round, ..Default::default() };
        if let Some(l) = self.lienzo.as_deref_mut() {
            l.stroke_path(camino, &p, &s, t, m);
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        if self.lienzo.is_some() {
            self.llenar(&redondeado(x, y, w, h, [r; 4]), c);
        }
    }

    pub fn circulo(&mut self, cx: f32, cy: f32, r: f32, c: Rgba) {
        if self.lienzo.is_some()
            && let Some(p) = PathBuilder::from_circle(cx, cy, r)
        {
            self.llenar(&p, c);
        }
    }

    pub fn linea(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, grosor: f32, c: Rgba) {
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(p) = pb.finish() {
            self.trazo(&p, grosor, c);
        }
    }

    /// Anillo de progreso: pista gris y arco de color desde arriba, en el sentido del reloj.
    pub fn anillo(&mut self, cx: f32, cy: f32, r: f32, grosor: f32, frac: f32, pista: Rgba, c: Rgba) {
        if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
            let s = Stroke { width: grosor, ..Default::default() };
            let (pp, t, m) = (self.pintura(pista), Transform::from_scale(self.escala, self.escala), self.mascara);
            if let Some(l) = self.lienzo.as_deref_mut() {
                l.stroke_path(&p, &pp, &s, t, m);
            }
        }
        let f = frac.clamp(0.0, 1.0);
        if f < 0.005 {
            return;
        }
        let n = ((96.0 * f) as usize).max(2);
        let mut pb = PathBuilder::new();
        for i in 0..=n {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f * i as f32 / n as f32;
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
        }
        if let Some(p) = pb.finish() {
            self.trazo(&p, grosor, c);
        }
    }

    /// Texto centrado verticalmente en `yc`; `alinear` 0 = izquierda, 0.5 = centro, 1 = derecha. Devuelve el ancho.
    pub fn texto(&mut self, s: &str, x: f32, yc: f32, tam: f32, f: u8, c: Rgba, alinear: f32) -> f32 {
        let ancho = self.fuentes.ancho(f, tam, s);
        if self.lienzo.is_none() {
            return ancho;
        }
        let k = self.fuentes.escala(f, tam);
        let base = if f == ICONOS { yc + tam / 2.0 } else { yc + tam * 0.36 };
        let mut gx = x - ancho * alinear;
        let e = self.escala;
        let pintura = self.pintura(c);
        let mut previo: Option<GlyphId> = None;
        for ch in s.chars() {
            let ft = self.fuentes.fuente(f);
            let id = ft.glyph_id(ch);
            if let Some(p) = previo {
                gx += ft.kern_unscaled(p, id) * k;
            }
            let avance = ft.h_advance_unscaled(id) * k;
            if let Some(camino) = self.fuentes.contorno(f, id) {
                let t = Transform::from_row(e * k, 0.0, 0.0, -e * k, e * gx, e * base);
                if let Some(l) = self.lienzo.as_deref_mut() {
                    l.fill_path(&camino, &pintura, FillRule::Winding, t, self.mascara);
                }
            }
            gx += avance;
            previo = Some(id);
        }
        ancho
    }

    /// Dibuja una imagen cuadrada de `tam` puntos con su esquina en (x, y).
    pub fn imagen(&mut self, img: &Pixmap, x: f32, y: f32, tam: f32) {
        let s = tam / img.width() as f32 * self.escala;
        let t = Transform::from_row(s, 0.0, 0.0, s, x * self.escala, y * self.escala);
        let pintura = PixmapPaint { opacity: self.alfa.clamp(0.0, 1.0), quality: FilterQuality::Bicubic, ..Default::default() };
        if let Some(l) = self.lienzo.as_deref_mut() {
            l.draw_pixmap(0, 0, img.as_ref(), &pintura, t, self.mascara);
        }
    }

    /// Un trazo dibujado en una caja de 24×24, escalado a `tam` con la esquina en (x, y).
    pub fn logo(&mut self, camino: &Path, x: f32, y: f32, tam: f32, c: Rgba) {
        let k = tam / 24.0 * self.escala;
        let (p, m) = (self.pintura(c), self.mascara);
        let t = Transform::from_row(k, 0.0, 0.0, k, x * self.escala, y * self.escala);
        if let Some(l) = self.lienzo.as_deref_mut() {
            l.fill_path(camino, &p, FillRule::Winding, t, m);
        }
    }

    pub fn icono(&mut self, codigo: u32, cx: f32, cy: f32, tam: f32, c: Rgba) {
        let s = char::from_u32(codigo).unwrap_or('?').to_string();
        self.texto(&s, cx, cy, tam, ICONOS, c, 0.5);
    }
}

/// Rectángulo con radios propios por esquina: [arriba-izq, arriba-der, abajo-der, abajo-izq].
pub fn redondeado(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> Path {
    let [a, b, c, d] = r.map(|v| v.min(w / 2.0).min(h / 2.0));
    let mut pb = PathBuilder::new();
    pb.move_to(x + a, y);
    pb.line_to(x + w - b, y);
    pb.cubic_to(x + w - b + K * b, y, x + w, y + b - K * b, x + w, y + b);
    pb.line_to(x + w, y + h - c);
    pb.cubic_to(x + w, y + h - c + K * c, x + w - c + K * c, y + h, x + w - c, y + h);
    pb.line_to(x + d, y + h);
    pb.cubic_to(x + d - K * d, y + h, x, y + h - d + K * d, x, y + h - d);
    pb.line_to(x, y + a);
    pb.cubic_to(x, y + a - K * a, x + a - K * a, y, x + a, y);
    pb.close();
    pb.finish().expect("rectángulo")
}

/// El notch: cuelga del borde de arriba, esquinas de abajo redondas y hombros cóncavos de radio `f` a los lados.
pub fn notch(f: f32, w: f32, h: f32, r: f32) -> Path {
    camino_notch(f, w, h, r, true)
}

/// El contorno del notch sin el lado de arriba (para el borde rojo de alerta).
pub fn borde_notch(f: f32, w: f32, h: f32, r: f32) -> Path {
    camino_notch(f, w, h, r, false)
}

fn camino_notch(f: f32, w: f32, h: f32, r: f32, cerrar: bool) -> Path {
    let (x0, x1) = (f, f + w);
    let r = r.min(w / 2.0).min(h - f);
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 0.0);
    pb.cubic_to(K * f, 0.0, x0, f - K * f, x0, f);
    pb.line_to(x0, h - r);
    pb.cubic_to(x0, h - r + K * r, x0 + r - K * r, h, x0 + r, h);
    pb.line_to(x1 - r, h);
    pb.cubic_to(x1 - r + K * r, h, x1, h - r + K * r, x1, h - r);
    pb.line_to(x1, f);
    pb.cubic_to(x1, f - K * f, x1 + f - K * f, 0.0, x1 + f, 0.0);
    if cerrar {
        pb.close();
    }
    pb.finish().expect("notch")
}
