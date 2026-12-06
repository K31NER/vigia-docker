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
    /// Primera fila visible de cada lista con scroll; la vista la ajusta si se pasa del final.
    pub inicios: &'a std::cell::Cell<[usize; 4]>,
    /// Imágenes (0), volúmenes (1) o redes (2) en Espacio.
    pub seccion: usize,
}

pub const LISTA_CONTENEDORES: usize = 0;
pub const LISTA_IMAGENES: usize = 1;
pub const LISTA_VOLUMENES: usize = 2;
pub const LISTA_REDES: usize = 3;

/// Una lista que muestra solo lo que cabe en `alto_max` y se recorre con la rueda, fila a fila.
/// Devuelve (primera, última+1, alto usado). Deja la zona `Lista` para la rueda y una barrita a la derecha.
#[allow(clippy::too_many_arguments)]
pub fn lista_con_scroll(
    p: &mut Pintor,
    t: &mut Toque,
    v: &Vista,
    cual: usize,
    alturas: &[f32],
    alto_max: f32,
    x: f32,
    w: f32,
    y: f32,
) -> (usize, usize, f32) {
    let n = alturas.len();
    // La última primera fila posible: desde ahí hasta el final cabe todo.
    let mut maximo = n;
    let mut suma = 0.0;
    while maximo > 0 && suma + alturas[maximo - 1] <= alto_max + 0.5 {
        maximo -= 1;
        suma += alturas[maximo];
    }
    let mut inicios = v.inicios.get();
    let desde = inicios[cual].min(maximo);
    inicios[cual] = desde;
    v.inicios.set(inicios);
    let (mut hasta, mut alto) = (desde, 0.0);
    while hasta < n && alto + alturas[hasta] <= alto_max + 0.5 {
        alto += alturas[hasta];
        hasta += 1;
    }
    // Primero la zona de la rueda: las filas se agregan después y quedan encima para los clics.
    t.zonas.push((Caja { x, y, w: w + 16.0, h: alto }, Zona::Lista(cual)));
    if desde > 0 || hasta < n {
        let (bx, pista) = (x + w + 9.0, alto - 6.0);
        p.rect(bx, y + 3.0, 3.0, pista, 1.5, [58, 58, 60, 160]);
        let visible = (hasta - desde) as f32 / n as f32;
        let inicio = desde as f32 / n as f32;
        p.rect(bx, y + 3.0 + pista * inicio, 3.0, (pista * visible).max(12.0), 1.5, GRIS);
    }
    (desde, hasta, alto)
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
