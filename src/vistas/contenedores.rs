//! Contenedores agrupados por proyecto de compose: iniciar, detener y reiniciar uno o todo el grupo.
//! La lista muestra 5 filas y el resto se recorre con la rueda (así el notch no crece con 15 proyectos).

use super::{LISTA_CONTENEDORES, Vista};
use crate::datos::{Contenedor, grupos};
use crate::dibujo::{NEGRITA, NORMAL, Pintor};
use crate::ui::*;
use std::collections::HashSet;

pub const ALTO_GRUPO: f32 = 44.0;
const ALTO_FILA: f32 = 30.0;
const ALTO_PUERTOS: f32 = 26.0;

#[derive(Clone, Copy)]
enum Item {
    Grupo(usize),
    Contenedor(usize),
}

/// Lo que se ve, en orden: cabeceras de grupo y, si el grupo está abierto, sus contenedores.
fn items(lista: &[Contenedor], expandidos: &HashSet<String>) -> Vec<(Item, f32)> {
    let mut v = vec![];
    for (gi, (nombre, indices)) in grupos(lista).iter().enumerate() {
        v.push((Item::Grupo(gi), ALTO_GRUPO));
        if expandidos.contains(nombre) {
            for &i in indices {
                let c = &lista[i];
                let alto = ALTO_FILA + if c.activo && !c.puertos.is_empty() { ALTO_PUERTOS } else { 0.0 };
                v.push((Item::Contenedor(i), alto));
            }
        }
    }
    v
}

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    let der = x + w;
    let Some(lista) = &v.d.contenedores else {
        p.texto("Cargando contenedores…", x, y + 10.0, 13.0, NORMAL, GRIS, 0.0);
        return y + 24.0;
    };
    if lista.is_empty() {
        p.texto("No hay contenedores.", x, y + 10.0, 13.0, NORMAL, GRIS, 0.0);
        return y + 24.0;
    }
    let libre = v.d.trabajando.is_none();
    y = super::caidas(p, t, v, x, w, y);
    let grupos = grupos(lista);
    let items = items(lista, v.expandidos);
    let alturas: Vec<f32> = items.iter().map(|(_, h)| *h).collect();
    let (desde, hasta, alto) = super::lista_con_scroll(p, t, v, LISTA_CONTENEDORES, &alturas, 5.0 * ALTO_GRUPO, x, w, y);

    let mut fy = y;
    for &(item, h) in &items[desde..hasta] {
        match item {
            Item::Grupo(gi) => {
                let (nombre, indices) = &grupos[gi];
                let activos = indices.iter().filter(|&&i| lista[i].activo).count();
                let abierto = v.expandidos.contains(nombre);
                // Cabecera del grupo: tocarla lo abre o lo cierra.
                let encima = t.zona(x, fy, w - 72.0, 38.0, Zona::Grupo(gi));
                p.rect(x, fy, w, 38.0, 12.0, if encima { BOTON_ENCIMA } else { BOTON });
                p.icono(if abierto { I_ABAJO } else { I_DERECHA }, x + 16.0, fy + 19.0, 20.0, GRIS);
                let color = if activos == indices.len() { VERDE } else if activos > 0 { AMARILLO } else { APAGADO };
                p.circulo(x + 34.0, fy + 19.0, 4.0, color);
                let cuenta = format!("{activos}/{}", indices.len());
                let ancho_nombre = w - 46.0 - 72.0 - p.fuentes.ancho(NORMAL, 12.0, &cuenta) - 10.0;
                p.texto(&recortar(p, nombre, 13.5, NEGRITA, ancho_nombre), x + 46.0, fy + 19.0, 13.5, NEGRITA, BLANCO, 0.0);
                p.texto(&cuenta, der - 76.0, fy + 19.0, 12.0, NORMAL, GRIS, 1.0);
                if libre {
                    if activos < indices.len() {
                        boton_icono(p, t, Zona::GrupoIniciar(gi), I_INICIAR, der - 52.0, fy + 19.0, VERDE);
                    }
                    if activos > 0 {
                        boton_icono(p, t, Zona::GrupoDetener(gi), I_DETENER, der - 20.0, fy + 19.0, ROJO);
                    }
                }
            }
            Item::Contenedor(i) => fila(p, t, v, &lista[i], i, libre, x, der, fy),
        }
        fy += h;
    }
    y + alto
}

#[allow(clippy::too_many_arguments)]
fn fila(p: &mut Pintor, t: &mut Toque, v: &Vista, c: &Contenedor, i: usize, libre: bool, x: f32, der: f32, y: f32) {
    let medio = y + 14.0;
    let cayo = super::caido(v, &c.id) && !c.activo;
    p.circulo(x + 34.0, medio, 3.5, if cayo { AMARILLO } else if c.activo { VERDE } else { APAGADO });
    let mut nx = x + 46.0;
    nx += insignia(p, c.lenguaje, nx, medio) + 7.0;
    let nombre = recortar(p, &c.nombre, 13.0, NORMAL, der - 170.0 - nx + 46.0);
    let ancho = p.texto(&nombre, nx, medio, 13.0, NORMAL, BLANCO, 0.0);
    let (estado, color) = if cayo { ("Se cayó", AMARILLO) } else { (c.estado, GRIS) };
    p.texto(estado, nx + ancho + 8.0, medio, 12.0, NORMAL, color, 0.0);
    // Registros: siempre (sobre todo si se cayó).
    let x_registros = if c.activo { der - 84.0 } else { der - 52.0 };
    boton_icono(p, t, Zona::Registros(i), I_REGISTROS, x_registros, medio, if cayo { AMARILLO } else { GRIS });
    if libre {
        if c.activo {
            boton_icono(p, t, Zona::Reiniciar(i), I_REINICIAR, der - 52.0, medio, GRIS);
            boton_icono(p, t, Zona::Detener(i), I_DETENER, der - 20.0, medio, ROJO);
        } else {
            boton_icono(p, t, Zona::Iniciar(i), I_INICIAR, der - 20.0, medio, VERDE);
        }
    }
    // Puertos publicados: tocar uno lo abre en el navegador.
    if c.activo && !c.puertos.is_empty() {
        let (mut px, py) = (x + 46.0, y + ALTO_FILA);
        for &puerto in c.puertos.iter().take(4) {
            let texto = format!(":{puerto}");
            let pw = p.fuentes.ancho(NORMAL, 12.0, &texto) + 30.0;
            if px + pw > der {
                break;
            }
            let encima = t.zona(px, py - 4.0, pw, 22.0, Zona::Puerto(puerto));
            p.rect(px, py - 4.0, pw, 22.0, 7.0, if encima { BOTON_ENCIMA } else { BOTON });
            p.icono(I_ABRIR, px + 11.0, py + 7.0, 13.0, if encima { BLANCO } else { GRIS });
            p.texto(&texto, px + 21.0, py + 7.0, 12.0, NORMAL, if encima { BLANCO } else { GRIS }, 0.0);
            px += pw + 6.0;
        }
    }
}
