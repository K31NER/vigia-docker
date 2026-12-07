//! Ajustes: el tope, compactar al cerrar, el permiso y ocultar.

use super::Vista;
use crate::dibujo::{NEGRITA, NORMAL, Pintor};
use crate::ui::*;

pub fn dibujar(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    if v.sub_notch {
        return notch(p, t, v, x, w, y);
    }
    let der = x + w;
    p.texto("Tope del disco", x, y + 14.0, 14.0, NORMAL, BLANCO, 0.0);
    mini_boton(p, t, Zona::Mas, "+", der - 30.0, y + 2.0);
    p.texto(&format!("{:.0} GB", v.cfg.tope_gb), der - 38.0, y + 14.0, 14.0, NEGRITA, BLANCO, 1.0);
    mini_boton(p, t, Zona::Menos, "−", der - 120.0, y + 2.0);
    y += 34.0;
    y = nota(p, "Si el disco de Docker pasa de aquí, el notch se pone en rojo y te avisa.", GRIS, x, w, y) + 6.0;

    p.texto("Margen de respaldo", x, y + 14.0, 14.0, NORMAL, BLANCO, 0.0);
    mini_boton(p, t, Zona::MargenMas, "+", der - 30.0, y + 2.0);
    p.texto(&format!("{:.0} GB", v.cfg.margen_gb), der - 38.0, y + 14.0, 14.0, NEGRITA, BLANCO, 1.0);
    mini_boton(p, t, Zona::MargenMenos, "−", der - 120.0, y + 2.0);
    y += 34.0;
    p.texto("Reiniciar Docker para compactar", x, y + 12.0, 14.0, NORMAL, BLANCO, 0.0);
    interruptor(p, t, Zona::ReinicioAuto, v.cfg.reinicio_auto, der - 40.0, y);
    y += 32.0;
    let texto = format!(
        "Al llegar a {:.0} GB avisa 60 s, cierra Docker, compacta y lo vuelve a abrir. Puedes cancelarlo.",
        v.cfg.tope_gb + v.cfg.margen_gb
    );
    y = nota(p, &texto, GRIS, x, w, y) + 6.0;
    y = separador(p, x, der, y);

    p.texto("Compactar al cerrar Docker", x, y + 12.0, 14.0, NORMAL, BLANCO, 0.0);
    interruptor(p, t, Zona::Auto, v.cfg.compactar_auto, der - 40.0, y);
    y += 32.0;
    y = nota(p, "Solo si hay más de 3 GB por recuperar. No borra datos: encoge el archivo del disco.", GRIS, x, w, y) + 6.0;

    if v.d.tarea == Some(false) {
        y = nota(p, "Para compactar solo hace falta dar permiso de administrador una vez.", AMARILLO, x, w, y);
        y = boton(p, t, Zona::Permiso, I_ENCENDER, "Dar permiso", true, x, w, y);
    }
    y = separador(p, x, der, y);
    let yb = y;
    y = boton(p, t, Zona::Notch, I_NOTCH, "Notch", true, x, w, y);
    p.icono(I_DERECHA, der - 18.0, yb + 19.0, 20.0, GRIS);
    boton(p, t, Zona::Ocultar, I_OCULTAR, "Ocultar hasta abrir Docker de nuevo", true, x, w, y)
}

/// Ajustes › Notch: si descansa como pastilla y cuánto tarda en volver a ella.
fn notch(p: &mut Pintor, t: &mut Toque, v: &Vista, x: f32, w: f32, mut y: f32) -> f32 {
    let der = x + w;
    let encima = t.zona(x, y, 120.0, 28.0, Zona::Atras);
    let color = if encima { BLANCO } else { GRIS };
    p.icono(I_IZQUIERDA, x + 8.0, y + 14.0, 20.0, color);
    p.texto("Ajustes", x + 22.0, y + 14.0, 13.0, NORMAL, color, 0.0);
    p.texto("Notch", x + w / 2.0, y + 14.0, 14.0, NEGRITA, BLANCO, 0.5);
    y += 36.0;

    p.texto("Mostrar al encender el PC", x, y + 12.0, 14.0, NORMAL, BLANCO, 0.0);
    interruptor(p, t, Zona::MostrarAlArrancar, v.cfg.mostrar_al_arrancar, der - 40.0, y);
    y += 32.0;
    y = nota(p, "Apagado, corre de fondo y aparece al abrir Docker, con doble clic al programa o con Ctrl + Alt + D.", GRIS, x, w, y) + 6.0;
    y = separador(p, x, der, y);

    p.texto("Modo pastilla", x, y + 12.0, 14.0, NORMAL, BLANCO, 0.0);
    interruptor(p, t, Zona::Pastilla, v.cfg.pastilla, der - 40.0, y);
    y += 32.0;
    y = nota(p, "Con Docker abierto, el notch descansa como una pastilla con el estado. Al tocarla muestra los indicadores.", GRIS, x, w, y) + 6.0;
    if v.cfg.pastilla {
        p.texto("Volver a la pastilla tras", x, y + 14.0, 14.0, NORMAL, BLANCO, 0.0);
        mini_boton(p, t, Zona::SegMas, "+", der - 30.0, y + 2.0);
        p.texto(&format!("{} s", v.cfg.pastilla_seg), der - 38.0, y + 14.0, 14.0, NEGRITA, BLANCO, 1.0);
        mini_boton(p, t, Zona::SegMenos, "−", der - 120.0, y + 2.0);
        y += 34.0;
        y = nota(p, "Tiempo sin el ratón encima de los indicadores (máximo 60 s).", GRIS, x, w, y) + 6.0;
    }
    y = separador(p, x, der, y);
    p.texto("Atajo de teclado", x, y + 12.0, 14.0, NORMAL, BLANCO, 0.0);
    p.texto("Ctrl + Alt + D", der, y + 12.0, 13.0, NEGRITA, GRIS, 1.0);
    y += 28.0;
    nota(p, "Abre y cierra el notch desde cualquier ventana.", GRIS, x, w, y)
}
