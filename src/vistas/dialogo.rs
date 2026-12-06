//! La ventana de aviso en el centro de la pantalla antes de reiniciar Docker para compactar.

use crate::dibujo::{NEGRITA, NORMAL, Pintor, Rgba, redondeado};
use crate::ui::*;
use tiny_skia::Pixmap;

pub const ANCHO: f32 = 440.0;
pub const ALTO: f32 = 244.0;
/// Margen alrededor de la tarjeta para la sombra.
pub const SOMBRA: f32 = 28.0;
const FONDO: Rgba = [20, 20, 22, 255];
const BORDE: Rgba = [52, 52, 56, 255];

pub struct Aviso<'a> {
    pub segundos: u64,
    pub total: u64,
    pub tope_gb: f64,
    pub margen_gb: f64,
    pub icono: &'a Pixmap,
}

/// Botón de la ventana: el principal va en naranja.
fn boton_dialogo(p: &mut Pintor, t: &mut Toque, zona: Zona, texto: &str, principal: bool, x: f32, y: f32, w: f32) {
    let encima = t.zona(x, y, w, 40.0, zona);
    let fondo = match (principal, encima) {
        (true, false) => NARANJA,
        (true, true) => [255, 133, 82, 255],
        (false, false) => BOTON,
        (false, true) => BOTON_ENCIMA,
    };
    p.rect(x, y, w, 40.0, 12.0, fondo);
    p.texto(texto, x + w / 2.0, y + 20.0, 14.0, NEGRITA, if principal { [20, 10, 4, 255] } else { BLANCO }, 0.5);
}

pub fn dibujar(p: &mut Pintor, t: &mut Toque, a: &Aviso) {
    let (x, y, w, h) = (SOMBRA, SOMBRA, ANCHO, ALTO);
    // Sombra suave: capas cada vez más grandes y transparentes.
    for i in (1..=SOMBRA as i32).step_by(2) {
        let i = i as f32;
        let alfa = ((1.0 - i / SOMBRA).powi(2) * 22.0) as u8;
        p.llenar(&redondeado(x - i, y - i + 6.0, w + 2.0 * i, h + 2.0 * i, [22.0 + i; 4]), [0, 0, 0, alfa]);
    }
    p.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 23.0, BORDE);
    p.rect(x, y, w, h, 22.0, FONDO);

    let (cx, cw) = (x + 24.0, w - 48.0);
    p.imagen(a.icono, cx, y + 24.0, 52.0);
    p.texto("Compactar el disco de Docker", cx + 68.0, y + 40.0, 17.0, NEGRITA, BLANCO, 0.0);
    let umbral = a.tope_gb + a.margen_gb;
    let sub = format!("Pasó de {umbral:.0} GB (tope {:.0} + respaldo {:.0})", a.tope_gb, a.margen_gb);
    p.texto(&sub, cx + 68.0, y + 62.0, 13.0, NORMAL, ROJO, 0.0);

    let cuerpo = "Docker se cerrará, compactará su disco y volverá a abrirse con los contenedores que tenías corriendo. Tarda uno o dos minutos.";
    let mut ty = y + 100.0;
    for l in p.fuentes.envolver(NORMAL, 13.5, cuerpo, cw) {
        p.texto(&l, cx, ty, 13.5, NORMAL, [210, 210, 215, 255], 0.0);
        ty += 20.0;
    }

    // Cuenta atrás.
    let by = y + 158.0;
    let frac = a.segundos as f32 / a.total.max(1) as f32;
    p.rect(cx, by, cw - 48.0, 6.0, 3.0, PISTA);
    if frac > 0.0 {
        p.rect(cx, by, (cw - 48.0) * frac, 6.0, 3.0, NARANJA);
    }
    p.texto(&format!("{} s", a.segundos), cx + cw, by + 3.0, 13.0, NEGRITA, BLANCO, 1.0);

    let w_boton = (cw - 12.0) / 2.0;
    let yb = y + h - 24.0 - 40.0;
    boton_dialogo(p, t, Zona::Cancelar, "Cancelar", false, cx, yb, w_boton);
    boton_dialogo(p, t, Zona::CompactarYa, "Compactar ahora", true, cx + w_boton + 12.0, yb, w_boton);
}
