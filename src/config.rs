//! Ajustes y estado compartido entre el vigilante, la barra y la compactación (en %APPDATA%\VigiaDocker).

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Tope del disco de Docker, en GB.
    pub tope_gb: f64,
    /// Compactar solo al cerrar Docker si hay espacio que recuperar.
    pub compactar_auto: bool,
    /// GB por encima del tope en los que se reinicia Docker para compactar.
    pub margen_gb: f64,
    /// Al pasar tope + margen: aviso de 60 s, cerrar Docker, compactar y volver a abrirlo.
    pub reinicio_auto: bool,
    /// Con Docker abierto, el notch descansa como pastilla (solo el estado) en vez de con los indicadores.
    pub pastilla: bool,
    /// Segundos sin el ratón encima para volver de los indicadores a la pastilla.
    pub pastilla_seg: u32,
    /// Mostrar el notch al encender el PC. Si no, corre de fondo y aparece con doble clic al programa,
    /// con Ctrl + Alt + D o al abrir Docker.
    pub mostrar_al_arrancar: bool,
    /// Volúmenes que nunca se borran desde el notch (nombre exacto, o prefijo terminado en «*»).
    pub protegidos: Vec<String>,
    /// Altura de la barra en la pantalla (puntos).
    pub y: Option<f32>,
}

impl Default for Config {
    fn default() -> Self {
        Self { tope_gb: 15.0, compactar_auto: true, margen_gb: 5.0, reinicio_auto: true, pastilla: true, pastilla_seg: 3, mostrar_al_arrancar: false, protegidos: vec![], y: None }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Estado {
    /// Lo que de verdad hay dentro del disco (medido tras el fstrim), en bytes.
    pub usado: Option<u64>,
    pub usado_cuando: u64,
    /// Compactar al cerrar Docker aunque no se pase del mínimo («Cerrar Docker y compactar»).
    pub forzar: bool,
    /// «Cerrar Docker» (sin compactar): la próxima vez que se cierre no se compacta.
    pub saltar: bool,
    /// Volver a abrir Docker cuando termine la compactación (reinicio automático).
    pub reabrir: bool,
    /// Contenedores que corrían antes del reinicio: se vuelven a iniciar al reabrir Docker
    /// (Docker no siempre los levanta solo, aunque tengan `restart: unless-stopped`).
    pub contenedores_a_reabrir: Vec<String>,
    pub compactando: bool,
    pub ultima: Option<Compactacion>,
    /// Las últimas compactaciones (la más reciente al final), para el gráfico del resumen.
    pub historial: Vec<Compactacion>,
    pub aviso: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Compactacion {
    pub cuando: u64,
    pub antes: u64,
    pub despues: u64,
}

pub fn carpeta() -> PathBuf {
    let c = PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("VigiaDocker");
    let _ = std::fs::create_dir_all(&c);
    c
}

pub fn leer<T: DeserializeOwned + Default>(nombre: &str) -> T {
    std::fs::read_to_string(carpeta().join(nombre))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn guardar<T: Serialize>(nombre: &str, valor: &T) {
    let ruta = carpeta().join(nombre);
    let tmp = ruta.with_extension("tmp");
    if let Ok(t) = serde_json::to_string_pretty(valor)
        && std::fs::write(&tmp, t).is_ok()
    {
        let _ = std::fs::rename(&tmp, &ruta);
    }
}

/// Cambia el estado leyendo lo último guardado (lo escriben varios procesos).
pub fn cambiar_estado(f: impl FnOnce(&mut Estado)) {
    let mut e: Estado = leer("estado.json");
    f(&mut e);
    guardar("estado.json", &e);
}

pub fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// ¿Este volumen está protegido (no se puede borrar desde el notch)?
pub fn protegido(cfg: &Config, nombre: &str) -> bool {
    cfg.protegidos.iter().any(|p| match p.strip_suffix('*') {
        Some(prefijo) => nombre.starts_with(prefijo),
        None => p == nombre,
    })
}
