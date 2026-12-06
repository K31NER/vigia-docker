//! Docker apagado: una pastilla mínima y, al tocarla, el botón para encenderlo.

use super::Vista;
use crate::dibujo::{NORMAL, Pintor};
use crate::ui::*;

pub const ANCHO: f32 = 170.0;
pub const ALTO: f32 = 32.0;

pub fn fila(p: &mut Pintor, v: &Vista, cx: f32) {
    let (texto, color) = if v.estado.compactando {
        ("Compactando…", AMARILLO)
    } else if v.d.trabajando.is_some() {
        ("Encendiendo…", AMARILLO)
    } else {
        ("Docker apagado", GRIS)
    };
    let ancho = p.fuentes.ancho(NORMAL, 13.0, texto) + 22.0;
    let x = cx - ancho / 2.0;
    p.icono(I_ENCENDER, x + 8.0, ALTO / 2.0, 15.0, color);
    p.texto(texto, x + 22.0, ALTO / 2.0, 13.0, NORMAL, color, 0.0);
}

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    if v.estado.compactando {
        y = nota(p, "Compactando el disco de Docker. Espera a que termine para encenderlo.", AMARILLO, x, w, y) + 4.0;
    }
    let libre = v.d.trabajando.is_none() && !v.estado.compactando;
    y = boton(p, t, Zona::Encender, I_ENCENDER, "Encender Docker", libre, x, w, y);
    if let Some(a) = &v.estado.aviso {
        y = aviso(p, x, w, y, AMARILLO, a) + 8.0;
    }
    boton(p, t, Zona::Ocultar, I_OCULTAR, "Ocultar hasta abrir Docker", true, x, w, y)
}
