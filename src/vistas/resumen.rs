//! Resumen: el disco frente al tope, RAM, CPU y las limpiezas.

use super::Vista;
use crate::dibujo::{NORMAL, Pintor, Rgba};
use crate::config::Compactacion;
use crate::sistema::{self, BASE, gb};
use crate::ui::*;

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    let (d, der) = (v.d, x + w);
    if v.pasado {
        let texto = format!("Pasaste el tope de {:.0} GB. Borra caché o imágenes para seguir trabajando.", v.cfg.tope_gb);
        y = aviso(p, x, w, y, ROJO, &texto) + 10.0;
    }
    y = super::caidas(p, t, v, x, w, y);
    if let Some(a) = &v.estado.aviso {
        y = aviso(p, x, w, y, AMARILLO, a) + 10.0;
    }

    let disco = d.vhdx.map_or("—".into(), |b| format!("{} de {:.0} GB", gb(b), v.cfg.tope_gb));
    fila_dato(p, x, der, y, I_DISCO, "Disco", &disco, if v.pasado { ROJO } else { NARANJA });
    y += 28.0;
    let detalle = match (d.usado, d.vhdx) {
        (Some(u), Some(b)) => format!("Dentro hay {} · al cerrar se recuperan {}", gb(u), gb(b.saturating_sub(u + BASE))),
        _ => "Midiendo lo que hay dentro…".into(),
    };
    p.texto(&detalle, x, y + 7.0, 12.0, NORMAL, GRIS, 0.0);
    y += 24.0;
    fila_dato(p, x, der, y, I_RAM, "RAM", &format!("{} de {}", gb(d.ram), gb(d.ram_total)), VERDE);
    y += 32.0;
    fila_dato(p, x, der, y, I_CPU, "CPU", &format!("{:.0} %", d.cpu), AMARILLO);
    y += 30.0;
    y = separador(p, x, der, y);

    let libre = d.trabajando.is_none();
    let (cache, imagenes) = (d.cache.unwrap_or(0), d.imagenes.unwrap_or(0));
    y = boton(p, t, Zona::Cache, I_CACHE, &format!("Borrar caché de compilación · {}", gb(cache)), libre && cache > 0, x, w, y);
    y = boton(p, t, Zona::Imagenes, I_IMAGENES, &format!("Borrar imágenes sin uso · {}", gb(imagenes)), libre && imagenes > 0, x, w, y);
    y = boton(p, t, Zona::Compactar, I_COMPACTAR, "Cerrar Docker y compactar", libre && d.tarea != Some(false), x, w, y);
    y = boton(p, t, Zona::Cerrar, I_CERRAR, "Solo cerrar Docker (sin compactar)", libre, x, w, y);

    // Historial (si hay al menos dos): antes en gris, después en naranja.
    let historial: Vec<&Compactacion> =
        if v.estado.historial.is_empty() { v.estado.ultima.iter().collect() } else { v.estado.historial.iter().collect() };
    if historial.len() >= 2 {
        y = grafico(p, x, w, y + 4.0, &historial);
    }
    if let Some(u) = &v.estado.ultima {
        let texto = format!("Última compactación {}: {} → {}", sistema::hace(u.cuando), gb(u.antes), gb(u.despues));
        p.texto(&texto, x, y + 4.0, 12.0, NORMAL, GRIS, 0.0);
        y += 20.0;
    }
    y
}

const ANTES: Rgba = GRIS;
const DESPUES: Rgba = NARANJA;

/// Barras emparejadas por compactación (antes / después), con leyenda. Ancladas a la línea base.
fn grafico(p: &mut Pintor, x: f32, w: f32, y: f32, h: &[&Compactacion]) -> f32 {
    p.texto("Compactaciones", x, y + 8.0, 12.0, NORMAL, GRIS, 0.0);
    // Leyenda a la derecha: muestra de color + nombre (el texto va en gris, no del color de la serie).
    let mut lx = x + w;
    for (nombre, color) in [("Después", DESPUES), ("Antes", ANTES)] {
        lx -= p.fuentes.ancho(NORMAL, 11.0, nombre);
        p.texto(nombre, lx, y + 8.0, 11.0, NORMAL, GRIS, 0.0);
        p.rect(lx - 13.0, y + 4.0, 8.0, 8.0, 2.0, color);
        lx -= 24.0;
    }
    let (alto, arriba) = (40.0, y + 22.0);
    let base = arriba + alto;
    let maximo = h.iter().map(|c| c.antes.max(c.despues)).max().unwrap_or(1).max(1) as f32;
    let grupo = w / h.len() as f32;
    let (barra, hueco) = (8.0, 2.0);
    for (i, c) in h.iter().enumerate() {
        let cx = x + grupo * (i as f32 + 0.5);
        for (j, (valor, color)) in [(c.antes, ANTES), (c.despues, DESPUES)].into_iter().enumerate() {
            let bh = (valor as f32 / maximo * alto).max(2.0);
            let bx = cx - barra - hueco / 2.0 + j as f32 * (barra + hueco);
            // Punta redondeada arriba, base recta sobre la línea.
            p.rect(bx, base - bh, barra, bh, 3.0, color);
            p.rect(bx, base - bh.min(3.0), barra, bh.min(3.0), 0.0, color);
        }
    }
    p.linea(x, base + 0.5, x + w, base + 0.5, 1.0, SEPARADOR);
    base + 8.0
}
