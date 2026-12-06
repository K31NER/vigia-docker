//! Espacio: imágenes y volúmenes con su tamaño. Solo se borra lo que no usa ningún contenedor, con una
//! confirmación («¿Borrar?»), y los volúmenes con candado nunca.

use super::{LISTA_IMAGENES, LISTA_VOLUMENES, Vista};
use crate::config;
use crate::dibujo::{NEGRITA, NORMAL, Pintor};
use crate::ui::*;

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    let Some(e) = &v.d.espacio else {
        p.texto("Cargando imágenes y volúmenes…", x, y + 10.0, 13.0, NORMAL, GRIS, 0.0);
        return y + 24.0;
    };
    let der = x + w;
    let libre = v.d.trabajando.is_none();

    // Cada lista muestra 5 y el resto con la rueda.
    y = titulo(p, "Imágenes", e.imagenes.len(), x, y);
    let (desde, hasta, alto) = super::lista_con_scroll(p, t, v, LISTA_IMAGENES, &vec![ALTO; e.imagenes.len()], 5.0 * ALTO, x, w, y);
    for (i, img) in e.imagenes.iter().enumerate().take(hasta).skip(desde) {
        let accion = (!img.en_uso && libre).then_some(Zona::BorrarImagen(i));
        let fy = y + (i - desde) as f32 * ALTO;
        fila(p, t, v, x, der, fy, None, img.lenguaje, &img.nombre, &img.tam, img.en_uso, accion);
    }
    y += alto + 8.0;
    y = titulo(p, "Volúmenes", e.volumenes.len(), x, y);
    let (desde, hasta, alto) = super::lista_con_scroll(p, t, v, LISTA_VOLUMENES, &vec![ALTO; e.volumenes.len()], 5.0 * ALTO, x, w, y);
    for (i, vol) in e.volumenes.iter().enumerate().take(hasta).skip(desde) {
        let candado = config::protegido(v.cfg, &vol.nombre);
        let accion = (!vol.en_uso && !candado && libre).then_some(Zona::BorrarVolumen(i));
        let fy = y + (i - desde) as f32 * ALTO;
        fila(p, t, v, x, der, fy, Some((Zona::Proteger(i), candado)), None, &vol.nombre, &vol.tam, vol.en_uso, accion);
    }
    y += alto;
    y += 4.0;
    nota(
        p,
        "Solo se borra lo que no usa ningún contenedor. Los volúmenes con candado nunca se borran desde aquí.",
        GRIS,
        x,
        w,
        y,
    )
}

const ALTO: f32 = 28.0;

fn titulo(p: &mut Pintor, texto: &str, n: usize, x: f32, y: f32) -> f32 {
    let ancho = p.texto(texto, x, y + 10.0, 13.0, NEGRITA, BLANCO, 0.0);
    p.texto(&n.to_string(), x + ancho + 8.0, y + 10.0, 12.0, NORMAL, GRIS, 0.0);
    y + 26.0
}

/// Una imagen o un volumen: [candado] nombre … tamaño [en uso | borrar].
#[allow(clippy::too_many_arguments)]
fn fila(
    p: &mut Pintor,
    t: &mut Toque,
    v: &Vista,
    x: f32,
    der: f32,
    y: f32,
    candado: Option<(Zona, bool)>,
    lenguaje: Option<crate::lenguajes::Lenguaje>,
    nombre: &str,
    tam: &str,
    en_uso: bool,
    borrar: Option<Zona>,
) -> f32 {
    let medio = y + 13.0;
    let mut nx = x + 4.0;
    if let Some((zona, puesto)) = candado {
        let encima = t.zona(x, y, 24.0, 26.0, zona);
        let color = if puesto { AMARILLO } else if encima { BLANCO } else { APAGADO };
        p.icono(if puesto { I_CANDADO } else { I_SIN_CANDADO }, x + 10.0, medio, 15.0, color);
        nx = x + 26.0;
    }
    if candado.is_none() {
        nx += insignia(p, lenguaje, nx, medio) + 8.0;
    }
    // A la derecha: la acción (o «en uso») y el tamaño.
    let confirmando = borrar.is_some() && v.confirmar == borrar;
    let ancho_accion = if confirmando { 74.0 } else { 28.0 };
    match borrar {
        Some(z) if confirmando => {
            let encima = t.zona(der - ancho_accion, y + 1.0, ancho_accion, 24.0, z);
            p.rect(der - ancho_accion, y + 1.0, ancho_accion, 24.0, 8.0, if encima { [200, 50, 45, 255] } else { ROJO });
            p.texto("¿Borrar?", der - ancho_accion / 2.0, medio, 12.0, NEGRITA, BLANCO, 0.5);
        }
        Some(z) => boton_icono(p, t, z, I_BORRAR, der - 14.0, medio, GRIS),
        None => {}
    }
    let estado = if en_uso { "en uso" } else { "" };
    let mut fin = der - ancho_accion - 6.0;
    if borrar.is_none() && !estado.is_empty() {
        fin = der - p.texto(estado, der, medio, 11.5, NORMAL, VERDE, 1.0) - 10.0;
    }
    let ancho_tam = p.texto(tam, fin, medio, 12.5, NORMAL, GRIS, 1.0);
    let nombre = recortar(p, nombre, 13.0, NORMAL, fin - ancho_tam - 10.0 - nx);
    p.texto(&nombre, nx, medio, 13.0, NORMAL, BLANCO, 0.0);
    y + ALTO
}
