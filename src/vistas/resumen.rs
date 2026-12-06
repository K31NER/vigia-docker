//! Resumen: el disco frente al tope, RAM, CPU y las limpiezas.

use super::Vista;
use crate::dibujo::{NORMAL, Pintor};
use crate::sistema::{self, BASE, gb};
use crate::ui::*;

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    let (d, der) = (v.d, x + w);
    if v.pasado {
        let texto = format!("Pasaste el tope de {:.0} GB. Borra caché o imágenes para seguir trabajando.", v.cfg.tope_gb);
        y = aviso(p, x, w, y, ROJO, &texto) + 10.0;
    }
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

    if let Some(u) = &v.estado.ultima {
        let texto = format!("Última compactación {}: {} → {}", sistema::hace(u.cuando), gb(u.antes), gb(u.despues));
        p.texto(&texto, x, y + 4.0, 12.0, NORMAL, GRIS, 0.0);
        y += 20.0;
    }
    y
}
