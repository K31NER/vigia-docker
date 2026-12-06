//! Todo lo que toca Windows, WSL y Docker.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output};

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

/// Evento con nombre para pedirle al vigilante que vuelva a mostrar el notch (doble clic al .exe).
const MOSTRAR: &str = r"Local\VigiaDockerMostrar";

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Lo crea el vigilante; devuelve el handle para esperar en él.
pub fn evento_mostrar() -> windows_sys::Win32::Foundation::HANDLE {
    use windows_sys::Win32::System::Threading::CreateEventW;
    let n = ancho(MOSTRAR);
    unsafe { CreateEventW(std::ptr::null(), 0, 0, n.as_ptr()) }
}

/// Lo llama una segunda instancia: avisa al vigilante que ya corre.
pub fn pedir_mostrar() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    let n = ancho(MOSTRAR);
    let h = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, n.as_ptr()) };
    if !h.is_null() {
        unsafe {
            SetEvent(h);
            CloseHandle(h);
        }
    }
}

/// Espera hasta `ms` o hasta que alguien pida mostrar el notch (true).
pub fn esperar_mostrar(h: windows_sys::Win32::Foundation::HANDLE, ms: u32) -> bool {
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    if h.is_null() {
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        return false;
    }
    unsafe { WaitForSingleObject(h, ms) == WAIT_OBJECT_0 }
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

pub struct Proceso {
    pub nombre: String,
    /// Memoria en uso (working set), en bytes.
    pub memoria: u64,
    /// Tiempo de CPU acumulado (usuario + núcleo), en unidades de 100 ns.
    pub tiempo: u64,
}

/// Todos los procesos con su memoria y tiempo de CPU, como el Administrador de tareas: también ve
/// `vmmemWSL` (la máquina de WSL), que no deja abrirse para leerla.
pub fn procesos() -> Vec<Proceso> {
    use windows_sys::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
    use windows_sys::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
    let mut tam: u32 = 512 * 1024;
    loop {
        // u64 para que la memoria quede alineada.
        let mut buf = vec![0u64; tam as usize / 8];
        let mut necesario = 0u32;
        let st = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast(), tam, &mut necesario) };
        if st == 0xC000_0004_u32 as i32 {
            tam = necesario.max(tam) + 64 * 1024;
            continue;
        }
        if st != 0 {
            return vec![];
        }
        let base = buf.as_ptr() as *const u8;
        let mut lista = vec![];
        let mut desplazamiento = 0usize;
        loop {
            let info = unsafe { &*(base.add(desplazamiento) as *const SYSTEM_PROCESS_INFORMATION) };
            let nombre = if info.ImageName.Buffer.is_null() {
                String::new()
            } else {
                String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(info.ImageName.Buffer, info.ImageName.Length as usize / 2) })
            };
            // En Reserved1 (desde el byte 8 de la estructura): UserTime en 32..40 y KernelTime en 40..48.
            let r = &info.Reserved1;
            let tiempo = u64::from_le_bytes(r[32..40].try_into().unwrap_or_default())
                + u64::from_le_bytes(r[40..48].try_into().unwrap_or_default());
            lista.push(Proceso { nombre, memoria: info.WorkingSetSize as u64, tiempo });
            if info.NextEntryOffset == 0 {
                break;
            }
            desplazamiento += info.NextEntryOffset as usize;
        }
        return lista;
    }
}

pub fn memoria_total() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { m.ullTotalPhys } else { 0 }
}

/// ¿Está abierto Docker Desktop?
pub fn docker_activo() -> bool {
    procesos().iter().any(|p| es_docker(&p.nombre))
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
