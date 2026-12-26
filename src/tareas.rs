//! Instalación (tarea programada + arranque con Windows) y la compactación en sí.
//!
//! La compactación corre con permisos de administrador sin pedirlos (tarea programada), así que:
//! - el programa se instala en Program Files, donde solo escribe un administrador, y la tarea apunta ahí;
//! - al instalar, el XML de la tarea también se escribe ahí, y solo se copia el .exe que de verdad está corriendo;
//! - los programas de Windows se llaman por su ruta completa en System32;
//! - la compactación no lee ni escribe en las carpetas del usuario: solo corre diskpart y avisa con un evento.

use crate::sistema::{self, COMPACTADO_BIEN, COMPACTADO_FALLO, TAREA, oculto_sistema};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const SIN_VENTANA: u32 = 0x0800_0000;

/// Como administrador: copia el programa a Program Files, crea la tarea que compacta (así luego no hay que
/// pedir permiso cada vez) y pone el vigilante a arrancar con Windows desde ahí.
pub fn instalar() {
    let (Some(carpeta), Some(destino)) = (sistema::carpeta_instalada(), sistema::exe_instalado()) else { return };
    // Una carpeta de verdad, no un enlace a otro sitio donde sí pueda escribir el usuario.
    if std::fs::create_dir_all(&carpeta).is_err() || !std::fs::symlink_metadata(&carpeta).is_ok_and(|m| m.is_dir()) {
        return;
    }
    if !sistema::corre_instalado() {
        // Se copia desde el archivo ya abierto y comprobado: el usuario puede poner otro en la misma ruta.
        let Some(mut origen) = sistema::abrir_si_es_este(&sistema::exe()) else { return };
        // Si la versión anterior está corriendo no se puede sobrescribir, pero sí renombrar.
        let viejo = carpeta.join("Vigia Docker.old");
        let _ = std::fs::remove_file(&viejo);
        if destino.exists() {
            let _ = std::fs::rename(&destino, &viejo);
        }
        if std::fs::File::create(&destino).and_then(|mut d| std::io::copy(&mut origen, &mut d)).is_err() {
            let _ = std::fs::remove_file(&destino);
            return;
        }
    }
    let exe = destino.to_string_lossy().to_string();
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
    // Junto al programa y no en %TEMP%: ahí el usuario, sin ser administrador, podría cambiarlo antes de que
    // schtasks lo lea. Si no se puede escribir, no se crea la tarea.
    let ruta = ruta_xml(&carpeta);
    // schtasks pide el XML en UTF-16 con BOM.
    let bytes: Vec<u8> = std::iter::once(0xFEFFu16).chain(xml.encode_utf16()).flat_map(|u| u.to_le_bytes()).collect();
    if std::fs::write(&ruta, &bytes).is_ok() {
        oculto_sistema("schtasks.exe", &["/create", "/tn", TAREA, "/xml", &ruta.to_string_lossy(), "/f"]);
    }
    let _ = std::fs::remove_file(&ruta);
    oculto_sistema("reg.exe", &["add", RUN, "/v", "VigiaDocker", "/t", "REG_SZ", "/d", &format!("\"{exe}\" --arranque"), "/f"]);
}

/// Definición de la tarea mientras se instala: en la carpeta protegida.
fn ruta_xml(carpeta: &Path) -> PathBuf {
    carpeta.join("tarea.xml")
}

pub fn desinstalar() {
    oculto_sistema("schtasks.exe", &["/delete", "/tn", TAREA, "/f"]);
    oculto_sistema("reg.exe", &["delete", RUN, "/v", "VigiaDocker", "/f"]);
}

/// Registro de la compactación, junto al programa en Program Files (el usuario lo puede leer, no cambiar).
fn registro(texto: &str) {
    let Some(c) = sistema::carpeta_instalada() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(c.join("compactar.log")) {
        let _ = writeln!(f, "{} {texto}", crate::config::ahora());
    }
}

/// La corre la tarea programada (elevada). Docker y WSL ya deben estar cerrados.
pub fn compactar() {
    // Solo desde Program Files: si la tarea apuntara a una copia que el usuario puede cambiar, no se corre.
    if !sistema::corre_instalado() {
        sistema::senalar(COMPACTADO_FALLO);
        return;
    }
    let fallo = |motivo: &str| {
        registro(motivo);
        sistema::senalar(COMPACTADO_FALLO);
    };
    let ruta = sistema::ruta_vhdx();
    registro(&format!("inicio; disco {}", ruta.display()));
    if sistema::docker_activo() {
        return fallo("Docker sigue abierto: no se compacta");
    }
    // La ruta va dentro de la orden de diskpart: nada de comillas ni saltos de línea, y un archivo de verdad.
    let texto = ruta.to_string_lossy();
    let normal = std::fs::symlink_metadata(&ruta).is_ok_and(|m| m.is_file());
    if texto.contains(['"', '\r', '\n']) || !texto.to_lowercase().ends_with(r"\docker_data.vhdx") || !normal {
        return fallo("ruta del disco no válida: no se compacta");
    }
    let guion = format!("select vdisk file=\"{texto}\"\r\nattach vdisk readonly\r\ncompact vdisk\r\ndetach vdisk\r\nexit\r\n");
    // El guion va directo a diskpart (sin archivo temporal que se pueda cambiar por el camino).
    let bien = Command::new(sistema::sistema32("diskpart.exe"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SIN_VENTANA)
        .spawn()
        .ok()
        .and_then(|mut hijo| {
            hijo.stdin.take()?.write_all(guion.as_bytes()).ok()?;
            hijo.wait().ok()
        })
        .is_some_and(|s| s.success());
    registro(&format!("diskpart {}", if bien { "bien" } else { "falló" }));
    sistema::senalar(if bien { COMPACTADO_BIEN } else { COMPACTADO_FALLO });
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn xml_en_la_carpeta_protegida() {
        let carpeta = crate::sistema::carpeta_instalada().unwrap();
        let ruta = super::ruta_xml(&carpeta);
        assert!(carpeta.is_absolute() && carpeta.ends_with("VigiaDocker"));
        assert_eq!(ruta.parent(), Some(carpeta.as_path()));
        assert!(!ruta.starts_with(std::env::temp_dir()));
    }
}
