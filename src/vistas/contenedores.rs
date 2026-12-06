//! Contenedores agrupados por proyecto de compose: iniciar, detener y reiniciar uno o todo el grupo.

use super::Vista;
use crate::datos::grupos;
use crate::dibujo::{NEGRITA, NORMAL, Pintor};
use crate::ui::*;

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
    for (gi, (nombre, indices)) in grupos(lista).iter().enumerate() {
        let activos = indices.iter().filter(|&&i| lista[i].activo).count();
        let abierto = v.expandidos.contains(nombre);
        // Cabecera del grupo: tocarla lo abre o lo cierra.
        let encima = t.zona(x, y, w - 72.0, 38.0, Zona::Grupo(gi));
        p.rect(x, y, w, 38.0, 12.0, if encima { BOTON_ENCIMA } else { BOTON });
        p.icono(if abierto { I_ABAJO } else { I_DERECHA }, x + 16.0, y + 19.0, 20.0, GRIS);
        let color = if activos == indices.len() { VERDE } else if activos > 0 { AMARILLO } else { APAGADO };
        p.circulo(x + 34.0, y + 19.0, 4.0, color);
        let cuenta = format!("{activos}/{}", indices.len());
        let ancho_nombre = w - 46.0 - 72.0 - p.fuentes.ancho(NORMAL, 12.0, &cuenta) - 10.0;
        p.texto(&recortar(p, nombre, 13.5, NEGRITA, ancho_nombre), x + 46.0, y + 19.0, 13.5, NEGRITA, BLANCO, 0.0);
        p.texto(&cuenta, der - 76.0, y + 19.0, 12.0, NORMAL, GRIS, 1.0);
        if libre {
            if activos < indices.len() {
                boton_icono(p, t, Zona::GrupoIniciar(gi), I_INICIAR, der - 52.0, y + 19.0, VERDE);
            }
            if activos > 0 {
                boton_icono(p, t, Zona::GrupoDetener(gi), I_DETENER, der - 20.0, y + 19.0, ROJO);
            }
        }
        y += 44.0;

        if abierto {
            for &i in indices {
                let c = &lista[i];
                let cayo = super::caido(v, &c.id) && !c.activo;
                p.circulo(x + 34.0, y + 14.0, 3.5, if cayo { AMARILLO } else if c.activo { VERDE } else { APAGADO });
                let nombre = recortar(p, &c.nombre, 13.0, NORMAL, w - 46.0 - 170.0);
                let ancho = p.texto(&nombre, x + 46.0, y + 14.0, 13.0, NORMAL, BLANCO, 0.0);
                let (estado, color) = if cayo { ("Se cayó", AMARILLO) } else { (c.estado, GRIS) };
                p.texto(estado, x + 46.0 + ancho + 8.0, y + 14.0, 12.0, NORMAL, color, 0.0);
                // Registros: siempre (sobre todo si se cayó).
                let x_registros = if c.activo { der - 84.0 } else { der - 52.0 };
                boton_icono(p, t, Zona::Registros(i), I_REGISTROS, x_registros, y + 14.0, if cayo { AMARILLO } else { GRIS });
                if libre {
                    if c.activo {
                        boton_icono(p, t, Zona::Reiniciar(i), I_REINICIAR, der - 52.0, y + 14.0, GRIS);
                        boton_icono(p, t, Zona::Detener(i), I_DETENER, der - 20.0, y + 14.0, ROJO);
                    } else {
                        boton_icono(p, t, Zona::Iniciar(i), I_INICIAR, der - 20.0, y + 14.0, VERDE);
                    }
                }
                y += 30.0;
                // Puertos publicados: tocar uno lo abre en el navegador.
                if c.activo && !c.puertos.is_empty() {
                    let mut px = x + 46.0;
                    for &puerto in c.puertos.iter().take(4) {
                        let texto = format!(":{puerto}");
                        let pw = p.fuentes.ancho(NORMAL, 12.0, &texto) + 30.0;
                        if px + pw > der {
                            break;
                        }
                        let encima = t.zona(px, y - 4.0, pw, 22.0, Zona::Puerto(puerto));
                        p.rect(px, y - 4.0, pw, 22.0, 7.0, if encima { BOTON_ENCIMA } else { BOTON });
                        p.icono(I_ABRIR, px + 11.0, y + 7.0, 13.0, if encima { BLANCO } else { GRIS });
                        p.texto(&texto, px + 21.0, y + 7.0, 12.0, NORMAL, if encima { BLANCO } else { GRIS }, 0.0);
                        px += pw + 6.0;
                    }
                    y += 26.0;
                }
            }
            y += 6.0;
        }
    }
    y
}
