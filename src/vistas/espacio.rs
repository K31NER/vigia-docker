//! Espacio: imágenes, volúmenes y redes, una lista a la vez (selector arriba), 7 filas y el resto con la rueda.
//! Solo se borra lo que no usa ningún contenedor, con confirmación («¿Borrar?»); los volúmenes con candado y
//! las redes de Docker, nunca.

use super::{LISTA_IMAGENES, LISTA_REDES, LISTA_VOLUMENES, Vista};
use crate::config;
use crate::dibujo::{NEGRITA, NORMAL, Pintor};
use crate::ui::*;

const FILAS: f32 = 7.0;

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    let Some(e) = &v.d.espacio else {
        p.texto("Cargando imágenes, volúmenes y redes…", x, y + 10.0, 13.0, NORMAL, GRIS, 0.0);
        return y + 24.0;
    };
    let der = x + w;
    let libre = v.d.trabajando.is_none();
    let opciones = [
        (Zona::Seccion(0), format!("Imágenes {}", e.imagenes.len())),
        (Zona::Seccion(1), format!("Volúmenes {}", e.volumenes.len())),
        (Zona::Seccion(2), format!("Redes {}", e.redes.len())),
    ];
    y = selector(p, t, &opciones, Zona::Seccion(v.seccion), x, w, y, 28.0, 12.0);

    let nota_final = match v.seccion {
        1 => {
            let (desde, hasta, alto) = super::lista_con_scroll(p, t, v, LISTA_VOLUMENES, &vec![ALTO; e.volumenes.len()], FILAS * ALTO, x, w, y);
            for (i, vol) in e.volumenes.iter().enumerate().take(hasta).skip(desde) {
                let candado = config::protegido(v.cfg, &vol.nombre);
                let accion = (!vol.en_uso && !candado && libre).then_some(Zona::BorrarVolumen(i));
                let fy = y + (i - desde) as f32 * ALTO;
                fila(p, t, v, x, der, fy, Inicio::Candado(Zona::Proteger(i), candado), &vol.nombre, &vol.tam, vol.en_uso, accion);
            }
            y += alto;
            "Solo se borran los que no usa ningún contenedor. Los que tienen candado nunca se borran desde aquí."
        }
        2 => {
            let (desde, hasta, alto) = super::lista_con_scroll(p, t, v, LISTA_REDES, &vec![ALTO; e.redes.len()], FILAS * ALTO, x, w, y);
            for (i, red) in e.redes.iter().enumerate().take(hasta).skip(desde) {
                let accion = (!red.en_uso && !red.sistema && libre).then_some(Zona::BorrarRed(i));
                let fy = y + (i - desde) as f32 * ALTO;
                let etiqueta = if red.sistema { format!("{} · Docker", red.driver) } else { red.driver.clone() };
                fila(p, t, v, x, der, fy, Inicio::Icono(I_RED), &red.nombre, &etiqueta, red.en_uso, accion);
            }
            y += alto;
            "Solo se borran las que no tienen contenedores conectados. Las de Docker (bridge, host, none) no se borran."
        }
        _ => {
            let (desde, hasta, alto) = super::lista_con_scroll(p, t, v, LISTA_IMAGENES, &vec![ALTO; e.imagenes.len()], FILAS * ALTO, x, w, y);
            for (i, img) in e.imagenes.iter().enumerate().take(hasta).skip(desde) {
                let accion = (!img.en_uso && libre).then_some(Zona::BorrarImagen(i));
                let fy = y + (i - desde) as f32 * ALTO;
                fila(p, t, v, x, der, fy, Inicio::Logo(img.lenguaje), &img.nombre, &img.tam, img.en_uso, accion);
            }
            y += alto;
            "Solo se borran las que no usa ningún contenedor."
        }
    };
    nota(p, nota_final, GRIS, x, w, y + 6.0)
}

/// Lo que va al comienzo de la fila.
enum Inicio {
    Logo(Option<crate::lenguajes::Lenguaje>),
    Candado(Zona, bool),
    Icono(u32),
}

const ALTO: f32 = 28.0;


/// Una imagen o un volumen: [candado] nombre … tamaño [en uso | borrar].
#[allow(clippy::too_many_arguments)]
fn fila(
    p: &mut Pintor,
    t: &mut Toque,
    v: &Vista,
    x: f32,
    der: f32,
    y: f32,
    inicio: Inicio,
    nombre: &str,
    tam: &str,
    en_uso: bool,
    borrar: Option<Zona>,
) -> f32 {
    let medio = y + 13.0;
    let nx = match inicio {
        Inicio::Candado(zona, puesto) => {
            let encima = t.zona(x, y, 24.0, 26.0, zona);
            let color = if puesto { AMARILLO } else if encima { BLANCO } else { APAGADO };
            p.icono(if puesto { I_CANDADO } else { I_SIN_CANDADO }, x + 10.0, medio, 15.0, color);
            x + 26.0
        }
        Inicio::Logo(l) => x + 4.0 + insignia(p, l, x + 4.0, medio) + 8.0,
        Inicio::Icono(i) => {
            p.icono(i, x + 12.0, medio, 16.0, GRIS);
            x + 30.0
        }
    };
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
