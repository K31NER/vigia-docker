//! Docker apagado: una pastilla mínima y, al tocarla, el botón para encenderlo.

use super::Vista;
use crate::dibujo::{NORMAL, Pintor, Rgba};
use crate::sistema;
use crate::ui::*;

pub const ANCHO: f32 = 170.0;
pub const ALTO: f32 = 32.0;

/// Lo que dice la pastilla (el notch más pequeño): con Docker apagado o, con Docker abierto, el modo compacto.
pub fn pastilla(v: &Vista) -> (u32, String, Rgba) {
    if !v.d.docker {
        return if v.estado.compactando {
            (I_ENCENDER, "Compactando…".into(), AMARILLO)
        } else if v.d.trabajando.is_some() {
            (I_ENCENDER, "Encendiendo…".into(), AMARILLO)
        } else {
            (I_ENCENDER, "Docker apagado".into(), GRIS)
        };
    }
    if v.pasado {
        let usado = v.d.vhdx.map(sistema::gb).unwrap_or_default();
        (I_AVISO, format!("Disco en {usado} · tope {:.0} GB", v.cfg.tope_gb), ROJO)
    } else if let Some(c) = v.d.caidas.first() {
        let texto = if v.d.caidas.len() == 1 { format!("{} se cayó", c.nombre) } else { format!("Se cayeron {} contenedores", v.d.caidas.len()) };
        (I_AVISO, texto, AMARILLO)
    } else if let Some(t) = v.d.trabajando {
        (I_ENCENDER, format!("{t}…"), AMARILLO)
    } else {
        (I_ENCENDER, "Docker encendido".into(), VERDE)
    }
}

/// Ancho de la pastilla cerrada según su texto.
pub fn ancho(p: &mut Pintor, v: &Vista) -> f32 {
    let (_, texto, _) = pastilla(v);
    (p.fuentes.ancho(NORMAL, 13.0, &texto) + 22.0 + 48.0).max(ANCHO)
}

pub fn fila(p: &mut Pintor, v: &Vista, cx: f32) {
    let (icono, texto, color) = pastilla(v);
    let ancho = p.fuentes.ancho(NORMAL, 13.0, &texto) + 22.0;
    let x = cx - ancho / 2.0;
    p.icono(icono, x + 8.0, ALTO / 2.0, 15.0, color);
    p.texto(&texto, x + 22.0, ALTO / 2.0, 13.0, NORMAL, color, 0.0);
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
