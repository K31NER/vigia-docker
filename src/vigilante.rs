//! Proceso de fondo (casi sin memoria): abre la barra cuando se abre Docker y compacta cuando se cierra.

use crate::config::{self, Compactacion, Config, Estado};
use crate::sistema::{self, BASE, COMPACTADO_BIEN, COMPACTADO_FALLO, GB, TAREA, oculto};
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Por debajo de esto no vale la pena compactar.
const MINIMO: u64 = 3 * 1024 * 1024 * 1024;
/// Compactaciones que se guardan para el gráfico.
const HISTORIAL: usize = 8;

enum Resultado {
    Listo,
    Reintentar,
}

/// `mostrar`: si el notch sale de una vez. Si no, queda oculto hasta un doble clic al programa, el atajo
/// Ctrl + Alt + D o que se abra Docker.
pub fn correr(mostrar: bool) {
    let mut panel: Option<Child> = None;
    // Oculto: por «Ocultar» o por arrancar sin mostrar. Sale con Docker, el doble clic o el atajo.
    let mut oculto_por_usuario = !mostrar;
    // Con el notch cerrado el atajo lo tiene el vigilante; con el notch abierto, el notch.
    let mut atajo = false;
    let mut antes = sistema::docker_activo();
    // Docker se cerró: cuándo intentar compactar.
    let mut compactar_en: Option<Instant> = None;
    // Doble clic al .exe con el vigilante ya corriendo: vuelve a mostrar el notch al instante.
    let evento = sistema::evento_mostrar();
    let mut pedido = false;
    loop {
        let activo = sistema::docker_activo();
        if (activo && !antes) || pedido {
            oculto_por_usuario = false;
        }
        // El notch está siempre: dormido con Docker apagado, con los indicadores cuando está abierto.
        match panel.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => {}
            Some(Ok(Some(s))) if s.code() == Some(10) => {
                oculto_por_usuario = true;
                panel = None;
            }
            _ => {
                panel = None;
                if !oculto_por_usuario {
                    sistema::atajo(&mut atajo, false);
                    panel = Command::new(sistema::exe()).arg("--panel").spawn().ok();
                }
            }
        }
        if panel.is_none() {
            sistema::atajo(&mut atajo, true);
        }
        if activo {
            compactar_en = None;
        } else {
            if antes {
                // Se cerró: esperar a que Docker suelte el disco.
                compactar_en = Some(Instant::now() + Duration::from_secs(15));
            }
            if let Some(t) = compactar_en
                && Instant::now() >= t
            {
                compactar_en = match intentar() {
                    Resultado::Listo => None,
                    Resultado::Reintentar => Some(Instant::now() + Duration::from_secs(120)),
                };
            }
        }
        antes = activo;
        pedido = sistema::esperar_mostrar(evento, 4000);
    }
}

fn intentar() -> Resultado {
    let cfg: Config = config::leer("config.json");
    let est: Estado = config::leer("estado.json");
    if est.saltar {
        // «Solo cerrar Docker»: esta vez no se compacta.
        config::cambiar_estado(|e| e.saltar = false);
        return Resultado::Listo;
    }
    let tam = sistema::tam_vhdx().unwrap_or(0);
    let recuperable = est.usado.map(|u| tam.saturating_sub(u + BASE)).unwrap_or(0);
    let hace_falta = est.forzar || (cfg.compactar_auto && recuperable >= MINIMO);
    if !hace_falta || !sistema::tarea_instalada() {
        reabrir_si_toca(&est);
        return Resultado::Listo;
    }
    // Hay que apagar WSL para soltar el disco: si hay otra distribución abierta, se espera.
    let otras: Vec<String> = sistema::distros_abiertas().into_iter().filter(|d| !d.starts_with("docker-desktop")).collect();
    if !otras.is_empty() && est.reabrir {
        // Reinicio automático: no se deja Docker cerrado esperando; se reabre y se avisa.
        config::cambiar_estado(|e| {
            e.forzar = false;
            e.aviso = Some(format!("No se pudo compactar: {} estaba abierta en WSL.", otras.join(", ")));
        });
        reabrir_si_toca(&est);
        return Resultado::Listo;
    }
    if !otras.is_empty() {
        config::cambiar_estado(|e| {
            e.aviso = Some(format!(
                "Compactación en espera ({:.1} GB): cierra {} en WSL.",
                recuperable as f64 / GB,
                otras.join(", ")
            ))
        });
        return Resultado::Reintentar;
    }
    oculto("wsl", &["--shutdown"]);
    sleep(Duration::from_secs(3));
    config::cambiar_estado(|e| {
        e.forzar = false;
        e.aviso = None;
        e.compactando = true;
    });
    // La tarea (elevada) solo corre diskpart y avisa con un evento; el estado lo lleva el vigilante,
    // así el proceso de administrador no escribe en las carpetas del usuario.
    let antes = sistema::tam_vhdx().unwrap_or(0);
    let eventos = [sistema::crear_evento(COMPACTADO_BIEN), sistema::crear_evento(COMPACTADO_FALLO)];
    let reabrir = est.reabrir;
    std::thread::spawn(move || {
        let lanzada = sistema::oculto_sistema("schtasks.exe", &["/run", "/tn", TAREA]).is_some_and(|o| o.status.success());
        // La tarea tiene 15 min como máximo.
        let bien = lanzada && sistema::esperar_eventos(&eventos, 16 * 60 * 1000) == Some(0);
        let despues = sistema::tam_vhdx().unwrap_or(antes);
        config::cambiar_estado(|e| {
            e.compactando = false;
            if bien {
                let c = Compactacion { cuando: config::ahora(), antes, despues };
                if e.historial.is_empty()
                    && let Some(u) = e.ultima.clone()
                {
                    e.historial.push(u);
                }
                e.historial.push(c.clone());
                let sobra = e.historial.len().saturating_sub(HISTORIAL);
                e.historial.drain(..sobra);
                e.ultima = Some(c);
                e.aviso = None;
            } else {
                e.aviso = Some("No se pudo compactar el disco (¿Docker o WSL seguían usándolo?).".into());
            }
        });
        if reabrir {
            reabrir_si_toca(&config::leer("estado.json"));
        }
    });
    Resultado::Listo
}

/// Si Docker se cerró para compactar, volver a abrirlo y levantar los contenedores que corrían.
fn reabrir_si_toca(est: &Estado) {
    if !est.reabrir {
        return;
    }
    let ids = est.contenedores_a_reabrir.clone();
    config::cambiar_estado(|e| {
        e.reabrir = false;
        e.contenedores_a_reabrir.clear();
    });
    std::thread::spawn(move || {
        oculto("docker", &["desktop", "start"]);
        if ids.is_empty() {
            return;
        }
        // Esperar al motor (hasta 3 min) y arrancar lo que estaba corriendo.
        let limite = Instant::now() + Duration::from_secs(180);
        while Instant::now() < limite && !sistema::motor_listo() {
            sleep(Duration::from_secs(3));
        }
        let args: Vec<&str> = std::iter::once("start").chain(ids.iter().map(String::as_str)).collect();
        oculto("docker", &args);
    });
}
