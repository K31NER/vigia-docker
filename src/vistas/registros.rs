//! Ventana flotante con las últimas líneas de un contenedor (se releen cada pocos segundos).

use crate::datos::Registros;
use crate::dibujo::{MONO, NEGRITA, NORMAL, Pintor};
use crate::ui::*;

pub const ANCHO: f32 = 660.0;
pub const ALTO: f32 = 460.0;
pub const SOMBRA: f32 = 24.0;
const CABECERA: f32 = 64.0;
const LINEA: f32 = 17.0;
const TAM: f32 = 12.0;

/// Las líneas partidas al ancho de la ventana (letra monoespaciada: se corta por número de letras).
pub fn renglones(p: &Pintor, r: &Registros) -> Vec<String> {
    let letra = p.fuentes.ancho(MONO, TAM, "M").max(1.0);
    let caben = ((ANCHO - 2.0 * 22.0) / letra).floor().max(10.0) as usize;
    let mut v = vec![];
    for l in &r.lineas {
        let letras: Vec<char> = l.chars().map(|c| if c == '\t' { ' ' } else { c }).collect();
        if letras.is_empty() {
            v.push(String::new());
        }
        for trozo in letras.chunks(caben) {
            v.push(trozo.iter().collect());
        }
    }
    v
}

/// Alto visible del texto.
pub fn alto_cuerpo() -> f32 {
    ALTO - CABECERA - 16.0
}

pub fn alto_contenido(n: usize) -> f32 {
    n as f32 * LINEA
}

pub fn dibujar(p: &mut Pintor, t: &mut Toque, r: Option<&Registros>, renglones: &[String], desplazamiento: f32, copiado: bool) {
    let (x0, y0) = (SOMBRA, SOMBRA);
    // Sombra suave y tarjeta.
    for i in 0..6 {
        let s = (6 - i) as f32 * 3.0;
        p.rect(x0 - s, y0 - s + 4.0, ANCHO + 2.0 * s, ALTO + 2.0 * s, 22.0 + s, [0, 0, 0, 10]);
    }
    p.rect(x0, y0, ANCHO, ALTO, 18.0, [22, 22, 24, 255]);

    let titulo = r.map_or("Cargando…", |r| r.titulo.as_str());
    p.icono(I_REGISTROS, x0 + 30.0, y0 + 32.0, 22.0, NARANJA);
    p.texto("Registros", x0 + 50.0, y0 + 24.0, 15.0, NEGRITA, BLANCO, 0.0);
    p.texto(titulo, x0 + 50.0, y0 + 43.0, 12.0, NORMAL, GRIS, 0.0);
    // Botones arriba a la derecha.
    let der = x0 + ANCHO - 16.0;
    boton_icono(p, t, Zona::CerrarRegistros, I_X, der - 14.0, y0 + 32.0, GRIS);
    let (cw, cx) = (96.0, der - 34.0 - 96.0);
    let encima = t.zona(cx, y0 + 19.0, cw, 26.0, Zona::Copiar);
    p.rect(cx, y0 + 19.0, cw, 26.0, 8.0, if encima { BOTON_ENCIMA } else { BOTON });
    p.icono(I_COPIAR, cx + 16.0, y0 + 32.0, 14.0, BLANCO);
    p.texto(if copiado { "Copiado" } else { "Copiar" }, cx + 30.0, y0 + 32.0, 12.5, NORMAL, if copiado { VERDE } else { BLANCO }, 0.0);

    // Cuerpo: solo los renglones que caben enteros (el resto se ve con la rueda).
    let (arriba, abajo) = (y0 + CABECERA, y0 + CABECERA + alto_cuerpo());
    p.rect(x0 + 10.0, arriba - 4.0, ANCHO - 20.0, alto_cuerpo() + 8.0, 12.0, [12, 12, 13, 255]);
    if r.is_some_and(|r| r.lineas.is_empty()) {
        p.texto("Este contenedor no ha escrito nada.", x0 + 22.0, arriba + 12.0, 12.5, NORMAL, GRIS, 0.0);
    }
    for (i, l) in renglones.iter().enumerate() {
        let y = arriba + i as f32 * LINEA - desplazamiento;
        if y < arriba - 0.5 || y + LINEA > abajo + 0.5 {
            continue;
        }
        p.texto(l, x0 + 22.0, y + LINEA / 2.0, TAM, MONO, [220, 220, 224, 255], 0.0);
    }
}
