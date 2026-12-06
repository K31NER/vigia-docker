//! Proceso de fondo (casi sin memoria): abre la barra cuando se abre Docker y compacta cuando se cierra.

use crate::config::{self, Config, Estado};
use crate::sistema::{self, BASE, GB, TAREA, oculto};
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Por debajo de esto no vale la pena compactar.
const MINIMO: u64 = 3 * 1024 * 1024 * 1024;

enum Resultado {
    Listo,
    Reintentar,
}

pub fn correr() {
    let mut panel: Option<Child> = None;
    // «Ocultar»: no se vuelve a mostrar hasta la próxima vez que se abra Docker.
    let mut oculto_por_usuario = false;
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
                if !oculto_por_usuario {
                    panel = Command::new(sistema::exe()).arg("--panel").spawn().ok();
                }
            }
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
    });
    let inicio = config::ahora();
    oculto("schtasks", &["/run", "/tn", TAREA]);
    if est.reabrir {
        // Esperar a que termine la compactación y volver a abrir Docker.
        std::thread::spawn(move || {
            let limite = Instant::now() + Duration::from_secs(600);
            while Instant::now() < limite {
                sleep(Duration::from_secs(3));
                let e: Estado = config::leer("estado.json");
                let terminada = e.ultima.as_ref().is_some_and(|u| u.cuando >= inicio) || e.aviso.is_some();
                if terminada && !e.compactando {
                    break;
                }
            }
            reabrir_si_toca(&config::leer("estado.json"));
        });
    }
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
