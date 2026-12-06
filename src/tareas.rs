//! Instalación (tarea programada + arranque con Windows) y la compactación en sí.

use crate::config::{self, Compactacion};
use crate::sistema::{self, TAREA, oculto};

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Como administrador: crea la tarea que compacta (así luego no hay que pedir permiso cada vez)
/// y pone el vigilante a arrancar con Windows.
pub fn instalar() {
    let exe = sistema::exe().to_string_lossy().to_string();
    // En XML para poder quitar «solo con corriente»: en un portátil con batería la tarea se quedaba en cola.
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Compacta el disco de Docker (Vigía Docker)</Description></RegistrationInfo>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <ExecutionTimeLimit>PT15M</ExecutionTimeLimit>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command><Arguments>--compactar</Arguments></Exec></Actions>
</Task>"#
    );
    let ruta = std::env::temp_dir().join("vigia_tarea.xml");
    // schtasks pide el XML en UTF-16 con BOM.
    let bytes: Vec<u8> = std::iter::once(0xFEFFu16).chain(xml.encode_utf16()).flat_map(|u| u.to_le_bytes()).collect();
    if std::fs::write(&ruta, bytes).is_ok() {
        oculto("schtasks", &["/create", "/tn", TAREA, "/xml", &ruta.to_string_lossy(), "/f"]);
        let _ = std::fs::remove_file(&ruta);
    }
    oculto("reg", &["add", RUN, "/v", "VigiaDocker", "/t", "REG_SZ", "/d", &format!("\"{exe}\""), "/f"]);
}

pub fn desinstalar() {
    oculto("schtasks", &["/delete", "/tn", TAREA, "/f"]);
    oculto("reg", &["delete", RUN, "/v", "VigiaDocker", "/f"]);
}

/// La corre la tarea programada (elevada). Docker y WSL ya deben estar cerrados.
/// Deja constancia de cada paso en %APPDATA%\VigiaDocker\compactar.log.
fn registro(texto: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(config::carpeta().join("compactar.log")) {
        let _ = writeln!(f, "{} {texto}", config::ahora());
    }
}

pub fn compactar() {
    registro(&format!("inicio; disco {}", sistema::ruta_vhdx().display()));
    let mut sys = sysinfo::System::new();
    if sistema::docker_activo(&mut sys) {
        registro("Docker sigue abierto: no se compacta");
        return;
    }
    let Some(antes) = sistema::tam_vhdx() else {
        registro("no se encontró el disco");
        return;
    };
    config::cambiar_estado(|e| e.compactando = true);
    let guion = format!(
        "select vdisk file=\"{}\"\r\nattach vdisk readonly\r\ncompact vdisk\r\ndetach vdisk\r\nexit\r\n",
        sistema::ruta_vhdx().display()
    );
    let ruta = std::env::temp_dir().join("vigia_compactar.txt");
    let bien = std::fs::write(&ruta, guion).is_ok()
        && oculto("diskpart", &["/s", &ruta.to_string_lossy()]).is_some_and(|o| o.status.success());
    let _ = std::fs::remove_file(&ruta);
    registro(&format!("diskpart {}", if bien { "bien" } else { "falló" }));
    let despues = sistema::tam_vhdx().unwrap_or(antes);
    config::cambiar_estado(|e| {
        e.compactando = false;
        if bien {
            e.ultima = Some(Compactacion { cuando: config::ahora(), antes, despues });
            e.aviso = None;
        } else {
            e.aviso = Some("No se pudo compactar el disco (¿Docker o WSL seguían usándolo?).".into());
        }
    });
}
