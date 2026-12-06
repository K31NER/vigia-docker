//! Cada parte de la tarjeta desplegada, por responsabilidad. Todas dibujan desde `y` y devuelven dónde terminan
//! (sin lienzo solo miden).

pub mod ajustes;
pub mod contenedores;
pub mod dialogo;
pub mod dormido;
pub mod espacio;
pub mod registros;
pub mod resumen;

use crate::config::{Config, Estado};
use crate::datos::Datos;
use crate::dibujo::{NORMAL, Pintor};
use crate::sistema;
use crate::ui::*;
use std::collections::HashSet;

pub struct Vista<'a> {
    pub d: &'a Datos,
    pub cfg: &'a Config,
    pub estado: &'a Estado,
    pub pasado: bool,
    /// Grupos de contenedores abiertos.
    pub expandidos: &'a HashSet<String>,
    /// Dentro de Ajustes › Notch.
    pub sub_notch: bool,
    /// Botón de borrar esperando la confirmación.
    pub confirmar: Option<Zona>,
}

pub const ALTO_FILA: f32 = 46.0;
const ANILLO: f32 = 30.0;
const ITEM: f32 = 76.0;
pub const ANCHO_FILA: f32 = 3.0 * ITEM + 36.0;

/// La fila de arriba con Docker abierto: tres anillos con su porcentaje y el engrane.
pub fn fila(p: &mut Pintor, v: &Vista, inicio: f32, engrane_activo: bool) {
    let d = v.d;
    let tope = v.cfg.tope_gb * sistema::GB;
    let frac_disco = d.vhdx.map(|b| (b as f64 / tope) as f32);
    let frac_ram = (d.ram_total > 0).then(|| d.ram as f32 / d.ram_total as f32);
    let indicadores = [
        (I_DISCO, frac_disco, if v.pasado { ROJO } else { NARANJA }),
        (I_RAM, frac_ram, VERDE),
        (I_CPU, Some(d.cpu / 100.0), AMARILLO),
    ];
    let medio = ALTO_FILA / 2.0;
    for (i, (icono, frac, color)) in indicadores.into_iter().enumerate() {
        let cx = inicio + i as f32 * ITEM + ANILLO / 2.0;
        p.anillo(cx, medio, ANILLO / 2.0 - 1.5, 3.0, frac.unwrap_or(0.0), PISTA, color);
        p.icono(icono, cx, medio, 16.0, BLANCO);
        let texto = frac.map_or("—".to_string(), |f| format!("{:.0}%", f * 100.0));
        p.texto(&texto, cx + ANILLO / 2.0 + 7.0, medio, 14.0, NORMAL, if color == ROJO { ROJO } else { BLANCO }, 0.0);
    }
    p.icono(I_AJUSTES, inicio + ANCHO_FILA - 14.0, medio, 22.0, if engrane_activo { BLANCO } else { GRIS });
}

/// Aviso de contenedores que se cayeron, con «Entendido» para quitarlo.
pub fn caidas(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, y: f32) -> f32 {
    let c = &v.d.caidas;
    let Some(primera) = c.first() else { return y };
    let texto = if c.len() == 1 {
        let de = primera.proyecto.as_ref().map(|p| format!(" ({p})")).unwrap_or_default();
        if primera.oom {
            format!("{}{de} se cayó: se quedó sin memoria.", primera.nombre)
        } else {
            format!("{}{de} se cayó con código {}.", primera.nombre, primera.codigo)
        }
    } else {
        let nombres: Vec<&str> = c.iter().take(3).map(|x| x.nombre.as_str()).collect();
        let mas = if c.len() > 3 { format!(" y {} más", c.len() - 3) } else { String::new() };
        format!("Se cayeron {} contenedores: {}{mas}.", c.len(), nombres.join(", "))
    };
    let y = aviso(p, x, w, y, AMARILLO, &texto) + 6.0;
    let (bw, bh) = (92.0, 26.0);
    let encima = t.zona(x + w - bw, y, bw, bh, Zona::Entendido);
    p.rect(x + w - bw, y, bw, bh, 8.0, if encima { BOTON_ENCIMA } else { BOTON });
    p.texto("Entendido", x + w - bw / 2.0, y + bh / 2.0, 12.5, NORMAL, BLANCO, 0.5);
    y + bh + 10.0
}

/// ¿Este contenedor (ID corto de `docker ps`) está entre los caídos?
pub fn caido(v: &Vista, id: &str) -> bool {
    !id.is_empty() && v.d.caidas.iter().any(|c| c.id.starts_with(id))
}
