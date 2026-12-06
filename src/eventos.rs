//! Avisa cuando un contenedor se cae. Escucha los eventos de Docker por su tubería (named pipe), sin lanzar
//! procesos ni preguntar cada pocos segundos: Docker empuja cada evento y el hilo duerme mientras tanto.
//!
//! Se cae = termina sin que nadie lo detuviera (no hubo `kill`/`stop` antes) y con código distinto de 0,
//! o lo mató la falta de memoria (`oom`). Un `docker stop`, `compose down` o cerrar Docker no avisan.

use crate::datos::{Caida, Datos};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Tuberías del motor de Docker Desktop (la nueva primero).
const TUBERIAS: [&str; 2] = [r"\\.\pipe\dockerDesktopLinuxEngine", r"\\.\pipe\docker_engine"];
/// Solo eventos de contenedores.
const PETICION: &str = "GET /events?filters=%7B%22type%22%3A%5B%22container%22%5D%7D HTTP/1.1\r\nHost: docker\r\n\r\n";
/// Un `kill`/`stop` así de reciente hace que el `die` que sigue sea intencional.
const INTENCIONAL: Duration = Duration::from_secs(60);

/// Abre la tubería del motor (None si Docker aún no responde).
pub fn conectar() -> Option<File> {
    TUBERIAS.iter().find_map(|t| std::fs::OpenOptions::new().read(true).write(true).open(t).ok())
}

/// Lee eventos hasta que Docker se cierre (la tubería se corta y el hilo termina).
pub fn escuchar(mut tuberia: File, datos: Arc<Mutex<Datos>>, avisar: fn()) {
    if tuberia.write_all(PETICION.as_bytes()).is_err() {
        return;
    }
    let mut r = BufReader::new(tuberia);
    // Cabeceras de la respuesta.
    let mut por_trozos = false;
    let mut linea = String::new();
    loop {
        linea.clear();
        if r.read_line(&mut linea).unwrap_or(0) == 0 {
            return;
        }
        if linea == "\r\n" {
            break;
        }
        if linea.to_ascii_lowercase().starts_with("transfer-encoding:") && linea.to_ascii_lowercase().contains("chunked") {
            por_trozos = true;
        }
    }
    let mut seguimiento = Seguimiento::default();
    let mut pendiente = String::new();
    loop {
        // Con «chunked» cada trozo dice su tamaño en hexadecimal; sin él, el cuerpo son líneas.
        if por_trozos {
            linea.clear();
            if r.read_line(&mut linea).unwrap_or(0) == 0 {
                return;
            }
            let Ok(tam) = usize::from_str_radix(linea.trim(), 16) else { return };
            if tam == 0 {
                return;
            }
            let mut trozo = vec![0u8; tam];
            if r.read_exact(&mut trozo).is_err() {
                return;
            }
            pendiente.push_str(&String::from_utf8_lossy(&trozo));
            let mut fin = String::new();
            let _ = r.read_line(&mut fin);
        } else {
            linea.clear();
            if r.read_line(&mut linea).unwrap_or(0) == 0 {
                return;
            }
            pendiente.push_str(&linea);
        }
        // Un trozo puede traer medio evento o varios: se procesan las líneas completas.
        while let Some(i) = pendiente.find('\n') {
            let evento: String = pendiente.drain(..=i).collect();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(evento.trim())
                && seguimiento.procesar(&v, &datos)
            {
                avisar();
            }
        }
    }
}

#[derive(Default)]
struct Seguimiento {
    detenidos: HashMap<String, Instant>,
    sin_memoria: HashSet<String>,
}

impl Seguimiento {
    /// Devuelve true si cambió la lista de caídas.
    fn procesar(&mut self, v: &serde_json::Value, datos: &Mutex<Datos>) -> bool {
        let accion = v.get("Action").or_else(|| v.get("status")).and_then(|a| a.as_str()).unwrap_or("");
        let actor = v.get("Actor");
        let Some(id) = actor.and_then(|a| a.get("ID")).and_then(|i| i.as_str()).map(str::to_string) else { return false };
        let atributo = |k: &str| actor.and_then(|a| a.get("Attributes")).and_then(|a| a.get(k)).and_then(|x| x.as_str()).map(str::to_string);
        // Los kill/stop viejos ya no cuentan.
        self.detenidos.retain(|_, t| t.elapsed() < INTENCIONAL);
        match accion {
            "kill" | "stop" => {
                self.detenidos.insert(id, Instant::now());
                false
            }
            "oom" => {
                self.sin_memoria.insert(id);
                false
            }
            "die" => {
                let intencional = self.detenidos.remove(&id).is_some();
                let oom = self.sin_memoria.remove(&id);
                let codigo = atributo("exitCode").unwrap_or_else(|| "?".into());
                if intencional || (codigo == "0" && !oom) {
                    return false;
                }
                let nombre = atributo("com.docker.compose.service").or_else(|| atributo("name")).unwrap_or_else(|| id[..12.min(id.len())].to_string());
                let proyecto = atributo("com.docker.compose.project");
                let Ok(mut d) = datos.lock() else { return false };
                d.caidas.retain(|c| c.id != id);
                d.caidas.push(Caida { id, nombre, proyecto, codigo, oom });
                true
            }
            "destroy" => {
                let Ok(mut d) = datos.lock() else { return false };
                let antes = d.caidas.len();
                d.caidas.retain(|c| c.id != id);
                antes != d.caidas.len()
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn evento(accion: &str, id: &str, extra: serde_json::Value) -> serde_json::Value {
        let mut atributos = json!({"name": "tienda-web-1", "com.docker.compose.service": "web", "com.docker.compose.project": "tienda"});
        if let (Some(a), Some(e)) = (atributos.as_object_mut(), extra.as_object()) {
            a.extend(e.clone());
        }
        json!({"Type": "container", "Action": accion, "Actor": {"ID": id, "Attributes": atributos}})
    }

    fn correr(eventos: &[serde_json::Value]) -> Vec<Caida> {
        let datos = Mutex::new(Datos::default());
        let mut s = Seguimiento::default();
        for e in eventos {
            s.procesar(e, &datos);
        }
        datos.into_inner().unwrap().caidas
    }

    #[test]
    fn caida_con_error_avisa() {
        let c = correr(&[evento("die", "abc123", json!({"exitCode": "1"}))]);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].nombre.as_str(), c[0].proyecto.as_deref(), c[0].codigo.as_str()), ("web", Some("tienda"), "1"));
    }

    #[test]
    fn detenerlo_no_avisa() {
        // docker stop / compose down / cerrar Docker: kill antes del die (con 137 o 143).
        assert!(correr(&[evento("kill", "abc", json!({"signal": "15"})), evento("die", "abc", json!({"exitCode": "143"}))]).is_empty());
        assert!(correr(&[evento("stop", "abc", json!({})), evento("die", "abc", json!({"exitCode": "137"}))]).is_empty());
    }

    #[test]
    fn terminar_bien_no_avisa() {
        assert!(correr(&[evento("die", "abc", json!({"exitCode": "0"}))]).is_empty());
    }

    #[test]
    fn sin_memoria_avisa() {
        let c = correr(&[evento("oom", "abc", json!({})), evento("die", "abc", json!({"exitCode": "137"}))]);
        assert!(c.len() == 1 && c[0].oom);
    }

    #[test]
    fn el_kill_de_otro_no_cuenta() {
        assert_eq!(correr(&[evento("kill", "otro", json!({})), evento("die", "abc", json!({"exitCode": "2"}))]).len(), 1);
    }

    #[test]
    fn borrarlo_quita_el_aviso_y_no_se_duplica() {
        let die = evento("die", "abc", json!({"exitCode": "1"}));
        assert_eq!(correr(&[die.clone(), die.clone()]).len(), 1);
        assert!(correr(&[die, evento("destroy", "abc", json!({}))]).is_empty());
    }
}
