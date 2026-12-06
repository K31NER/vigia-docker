//! Todo lo que toca Windows, WSL y Docker.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub const GB: f64 = 1024.0 * 1024.0 * 1024.0;
pub const TAREA: &str = r"VigiaDocker\Compactar";
/// Lo que ocupa el disco aunque esté vacío por dentro (sistema de archivos y Docker): no se recupera.
pub const BASE: u64 = 5 * 1024 * 1024 * 1024 / 2;
const SIN_VENTANA: u32 = 0x0800_0000;

/// Corre un programa sin abrir ventana de consola.
pub fn oculto(programa: &str, args: &[&str]) -> Option<Output> {
    Command::new(programa).args(args).creation_flags(SIN_VENTANA).output().ok()
}

pub fn instancia_unica(nombre: &str) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let ancho: Vec<u16> = nombre.encode_utf16().chain(Some(0)).collect();
    // El mutex vive lo que vive el proceso.
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, ancho.as_ptr()) };
    !h.is_null() && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
}

pub fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

pub fn ruta_vhdx() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join(r"Docker\wsl\disk\docker_data.vhdx")
}

pub fn tam_vhdx() -> Option<u64> {
    std::fs::metadata(ruta_vhdx()).ok().map(|m| m.len())
}

pub fn es_docker(nombre: &str) -> bool {
    nombre.eq_ignore_ascii_case("Docker Desktop.exe") || nombre.eq_ignore_ascii_case("com.docker.backend.exe")
}

/// ¿Está abierto Docker Desktop? (barato: solo nombres de procesos).
pub fn docker_activo(sys: &mut System) -> bool {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes().values().any(|p| es_docker(&p.name().to_string_lossy()))
}

pub fn motor_listo() -> bool {
    oculto("docker", &["info", "--format", "{{.ServerVersion}}"]).is_some_and(|o| o.status.success())
}

/// Avisa a Windows qué bloques quedaron libres dentro del disco (fstrim) y devuelve lo que de verdad hay.
/// Sin esto la compactación casi no recupera nada.
pub fn recortar() -> Option<u64> {
    let guion = "fstrim /mnt/docker-desktop-disk >/dev/null 2>&1 || fstrim -a >/dev/null 2>&1; \
                 df -B1 /mnt/docker-desktop-disk | awk 'NR==2{print $3}'";
    let o = oculto(
        "docker",
        &["run", "--rm", "--privileged", "--pid=host", "alpine", "nsenter", "-t", "1", "-m", "--", "sh", "-c", guion],
    )?;
    String::from_utf8_lossy(&o.stdout).trim().parse().ok()
}

/// «24.89GB» → bytes (Docker usa unidades de 1000).
fn bytes_de(texto: &str) -> Option<u64> {
    let t = texto.split_whitespace().next()?;
    let corte = t.find(|c: char| c.is_ascii_alphabetic())?;
    let (n, u) = t.split_at(corte);
    let n: f64 = n.parse().ok()?;
    let m = match u.to_ascii_uppercase().as_str() {
        "B" => 1.0,
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((n * m) as u64)
}

/// Lo que se puede borrar sin tocar contenedores ni volúmenes: (caché de compilación, imágenes sin uso).
pub fn recuperable_docker() -> (Option<u64>, Option<u64>) {
    let Some(o) = oculto("docker", &["system", "df", "--format", "{{.Type}}|{{.Reclaimable}}"]) else {
        return (None, None);
    };
    let (mut cache, mut imagenes) = (None, None);
    for l in String::from_utf8_lossy(&o.stdout).lines() {
        if let Some((tipo, valor)) = l.split_once('|') {
            match tipo.trim() {
                "Build Cache" => cache = bytes_de(valor),
                "Images" => imagenes = bytes_de(valor),
                _ => {}
            }
        }
    }
    (cache, imagenes)
}

/// Distribuciones de WSL abiertas (wsl responde en UTF-16).
pub fn distros_abiertas() -> Vec<String> {
    let Some(o) = oculto("wsl", &["-l", "--running", "-q"]) else { return vec![] };
    if !o.status.success() {
        return vec![];
    }
    let u: Vec<u16> = o.stdout.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    String::from_utf16_lossy(&u)
        .lines()
        .map(|l| l.trim().trim_matches('\0').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn tarea_instalada() -> bool {
    oculto("schtasks", &["/query", "/tn", TAREA]).is_some_and(|o| o.status.success())
}

/// Vuelve a lanzar este programa como administrador (Windows pide permiso).
pub fn como_admin(arg: &str) {
    let ruta = exe().to_string_lossy().replace('\'', "''");
    let orden = format!("Start-Process -FilePath '{ruta}' -ArgumentList '{arg}' -Verb RunAs");
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &orden])
        .creation_flags(SIN_VENTANA)
        .spawn();
}

/// «6,1 GB».
pub fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / GB).replace('.', ",")
}

/// «hace 5 min».
pub fn hace(cuando: u64) -> String {
    let s = crate::config::ahora().saturating_sub(cuando);
    match s {
        0..60 => "hace un momento".into(),
        60..3600 => format!("hace {} min", s / 60),
        3600..86400 => format!("hace {} h", s / 3600),
        _ => format!("hace {} días", s / 86400),
    }
}
