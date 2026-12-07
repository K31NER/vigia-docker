//! Colores, íconos, zonas que se pueden tocar y los controles comunes de la tarjeta.

use crate::dibujo::{NEGRITA, NORMAL, Pintor, Rgba};

pub const NEGRO: Rgba = [10, 10, 11, 255];
pub const BLANCO: Rgba = [255, 255, 255, 255];
pub const PISTA: Rgba = [58, 58, 60, 255];
pub const NARANJA: Rgba = [255, 106, 44, 255];
pub const VERDE: Rgba = [48, 209, 88, 255];
pub const AMARILLO: Rgba = [255, 214, 10, 255];
pub const ROJO: Rgba = [255, 69, 58, 255];
pub const GRIS: Rgba = [152, 152, 157, 255];
pub const APAGADO: Rgba = [90, 90, 94, 255];
pub const BOTON: Rgba = [28, 28, 30, 255];
pub const BOTON_ENCIMA: Rgba = [48, 48, 51, 255];
pub const SEPARADOR: Rgba = [44, 44, 46, 255];

// Material Icons (Google), variante redondeada.
pub const I_DISCO: u32 = 0xe1db;
pub const I_RAM: u32 = 0xe30d;
pub const I_CPU: u32 = 0xe322;
pub const I_AJUSTES: u32 = 0xe8b8;
pub const I_OCULTAR: u32 = 0xe8f5;
pub const I_CACHE: u32 = 0xf0ff;
pub const I_IMAGENES: u32 = 0xe16c;
pub const I_COMPACTAR: u32 = 0xe94d;
pub const I_AVISO: u32 = 0xe002;
pub const I_ENCENDER: u32 = 0xe8ac;
pub const I_INICIAR: u32 = 0xe037;
pub const I_DETENER: u32 = 0xe047;
pub const I_REINICIAR: u32 = 0xe5d5;
pub const I_ABAJO: u32 = 0xe5cf;
pub const I_DERECHA: u32 = 0xe5cc;
pub const I_CERRAR: u32 = 0xe8ac;
pub const I_IZQUIERDA: u32 = 0xe5cb;
pub const I_ABRIR: u32 = 0xe89e;
pub const I_REGISTROS: u32 = 0xe873;
pub const I_BORRAR: u32 = 0xe872;
pub const I_CANDADO: u32 = 0xe897;
pub const I_SIN_CANDADO: u32 = 0xe898;
pub const I_COPIAR: u32 = 0xe14d;
pub const I_X: u32 = 0xe5cd;
pub const I_RED: u32 = 0xeb2f;
pub const I_NOTCH: u32 = 0xe30b;

#[derive(Clone, Copy, PartialEq)]
pub enum Pestana {
    Resumen,
    Contenedores,
    Espacio,
    Ajustes,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Zona {
    Fila,
    Pestana(Pestana),
    Menos,
    Mas,
    Auto,
    Permiso,
    Cache,
    Imagenes,
    Compactar,
    Cerrar,
    Ocultar,
    Encender,
    MargenMenos,
    MargenMas,
    ReinicioAuto,
    Cancelar,
    CompactarYa,
    /// Ajustes › Notch.
    Notch,
    Atras,
    Pastilla,
    MostrarAlArrancar,
    SegMenos,
    SegMas,
    /// Índices de `datos::grupos` y de la lista de contenedores.
    Grupo(usize),
    GrupoIniciar(usize),
    GrupoDetener(usize),
    Iniciar(usize),
    Detener(usize),
    Reiniciar(usize),
    /// Abrir http://localhost:puerto en el navegador.
    Puerto(u16),
    /// Ya se vieron los contenedores caídos.
    Entendido,
    /// Índices de la lista de contenedores / de `Espacio`.
    Registros(usize),
    BorrarImagen(usize),
    BorrarVolumen(usize),
    Proteger(usize),
    Copiar,
    CerrarRegistros,
    /// Zona de una lista con scroll (solo para la rueda; no se toca).
    Lista(usize),
    BorrarRed(usize),
    /// Imágenes, volúmenes o redes dentro de Espacio.
    Seccion(usize),
}

#[derive(Clone, Copy)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Caja {
    pub fn tiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

pub type Zonas = Vec<(Caja, Zona)>;

/// Lo que una vista necesita para dibujarse: zonas que se pueden tocar y la que está bajo el ratón.
pub struct Toque<'a> {
    pub zonas: &'a mut Zonas,
    pub encima: Option<Zona>,
}

impl Toque<'_> {
    pub fn zona(&mut self, x: f32, y: f32, w: f32, h: f32, z: Zona) -> bool {
        self.zonas.push((Caja { x, y, w, h }, z));
        self.encima == Some(z)
    }
}

pub fn boton(p: &mut Pintor, t: &mut Toque, zona: Zona, icono: u32, texto: &str, activo: bool, x: f32, w: f32, y: f32) -> f32 {
    let encima = activo && t.zona(x, y, w, 38.0, zona);
    if !activo {
        t.zonas.pop();
    }
    let tinta = if activo { BLANCO } else { APAGADO };
    p.rect(x, y, w, 38.0, 12.0, if encima { BOTON_ENCIMA } else { BOTON });
    p.icono(icono, x + 20.0, y + 19.0, 19.0, tinta);
    p.texto(texto, x + 40.0, y + 19.0, 13.5, NORMAL, tinta, 0.0);
    y + 46.0
}

pub fn mini_boton(p: &mut Pintor, t: &mut Toque, zona: Zona, texto: &str, x: f32, y: f32) {
    let encima = t.zona(x, y, 30.0, 24.0, zona);
    p.rect(x, y, 30.0, 24.0, 8.0, if encima { BOTON_ENCIMA } else { BOTON });
    p.texto(texto, x + 15.0, y + 12.0, 15.0, NEGRITA, BLANCO, 0.5);
}

/// Botón redondo de solo ícono (centro cx, cy).
pub fn boton_icono(p: &mut Pintor, t: &mut Toque, zona: Zona, icono: u32, cx: f32, cy: f32, color: Rgba) {
    if t.zona(cx - 14.0, cy - 14.0, 28.0, 28.0, zona) {
        p.circulo(cx, cy, 14.0, BOTON_ENCIMA);
    }
    p.icono(icono, cx, cy, 18.0, color);
}

pub fn interruptor(p: &mut Pintor, t: &mut Toque, zona: Zona, on: bool, x: f32, y: f32) {
    t.zona(x, y, 40.0, 24.0, zona);
    p.rect(x, y, 40.0, 24.0, 12.0, if on { VERDE } else { PISTA });
    p.circulo(if on { x + 28.0 } else { x + 12.0 }, y + 12.0, 10.0, BLANCO);
}

pub fn fila_dato(p: &mut Pintor, x: f32, der: f32, y: f32, icono: u32, titulo: &str, valor: &str, color: Rgba) {
    p.icono(icono, x + 10.0, y + 11.0, 20.0, color);
    p.texto(titulo, x + 30.0, y + 11.0, 14.0, NORMAL, GRIS, 0.0);
    p.texto(valor, der, y + 11.0, 14.0, NEGRITA, BLANCO, 1.0);
}

pub fn aviso(p: &mut Pintor, x: f32, w: f32, y: f32, color: Rgba, texto: &str) -> f32 {
    let lineas = p.fuentes.envolver(NORMAL, 13.0, texto, w - 46.0);
    let alto = (lineas.len() as f32 * 18.0 + 18.0).max(42.0);
    p.rect(x, y, w, alto, 12.0, [color[0], color[1], color[2], 46]);
    p.icono(I_AVISO, x + 19.0, y + 20.0, 18.0, color);
    for (i, l) in lineas.iter().enumerate() {
        p.texto(l, x + 36.0, y + 18.0 + i as f32 * 18.0, 13.0, NORMAL, BLANCO, 0.0);
    }
    y + alto
}

pub fn separador(p: &mut Pintor, x: f32, der: f32, y: f32) -> f32 {
    p.linea(x, y + 7.0, der, y + 7.0, 1.0, SEPARADOR);
    y + 16.0
}

/// Texto gris pequeño, partido en líneas.
pub fn nota(p: &mut Pintor, texto: &str, color: Rgba, x: f32, w: f32, mut y: f32) -> f32 {
    for l in p.fuentes.envolver(NORMAL, 12.0, texto, w) {
        p.texto(&l, x, y + 8.0, 12.0, NORMAL, color, 0.0);
        y += 17.0;
    }
    y + 4.0
}

/// Corta con «…» lo que no quepa.
pub fn recortar(p: &Pintor, s: &str, tam: f32, f: u8, ancho: f32) -> String {
    if p.fuentes.ancho(f, tam, s) <= ancho {
        return s.to_string();
    }
    let mut t: String = s.to_string();
    while !t.is_empty() && p.fuentes.ancho(f, tam, &format!("{t}…")) > ancho {
        t.pop();
    }
    format!("{t}…")
}

/// Selector de segmentos al estilo iOS.
pub fn segmentos(p: &mut Pintor, t: &mut Toque, actual: Pestana, x: f32, w: f32, y: f32) -> f32 {
    let opciones = [
        (Zona::Pestana(Pestana::Resumen), "Resumen".to_string()),
        (Zona::Pestana(Pestana::Contenedores), "Contenedores".to_string()),
        (Zona::Pestana(Pestana::Espacio), "Espacio".to_string()),
        (Zona::Pestana(Pestana::Ajustes), "Ajustes".to_string()),
    ];
    selector(p, t, &opciones, Zona::Pestana(actual), x, w, y, 32.0, 12.5)
}

/// Segmentos con cualquier zona: el elegido resaltado. Devuelve dónde termina.
#[allow(clippy::too_many_arguments)]
pub fn selector(p: &mut Pintor, t: &mut Toque, opciones: &[(Zona, String)], actual: Zona, x: f32, w: f32, y: f32, alto: f32, tam: f32) -> f32 {
    p.rect(x, y, w, alto, 10.0, BOTON);
    let ancho = (w - 4.0) / opciones.len() as f32;
    for (i, (zona, texto)) in opciones.iter().enumerate() {
        let sx = x + 2.0 + i as f32 * ancho;
        let encima = t.zona(sx, y, ancho, alto, *zona);
        let elegida = *zona == actual;
        if elegida {
            p.rect(sx, y + 2.0, ancho, alto - 4.0, 8.0, BOTON_ENCIMA);
        }
        let color = if elegida || encima { BLANCO } else { GRIS };
        p.texto(texto, sx + ancho / 2.0, y + alto / 2.0, tam, if elegida { NEGRITA } else { NORMAL }, color, 0.5);
    }
    y + alto + 10.0
}

/// Logo del lenguaje (o el genérico de Docker), de 16 puntos y centrado en `cy`. Devuelve su ancho.
pub fn insignia(p: &mut Pintor, l: Option<crate::lenguajes::Lenguaje>, x: f32, cy: f32) -> f32 {
    const TAM: f32 = 16.0;
    match crate::lenguajes::logo(l) {
        Some((camino, color)) => p.logo(camino, x, cy - TAM / 2.0, TAM, color),
        None => p.icono(I_IMAGENES, x + TAM / 2.0, cy, TAM, GRIS),
    }
    TAM
}
