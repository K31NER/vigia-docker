//! El lenguaje o servicio de una imagen, para mostrar una insignia de color junto a su nombre.
//! Se deduce de las variables que dejan las imágenes oficiales (`PYTHON_VERSION`, `NODE_VERSION`, `PG_MAJOR`…),
//! que heredan también las imágenes propias construidas sobre ellas; si no hay, del nombre.

use crate::dibujo::Rgba;
use std::sync::OnceLock;
use tiny_skia::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lenguaje {
    Python,
    Node,
    Go,
    Rust,
    Java,
    Dotnet,
    Php,
    Ruby,
    Postgres,
    Mysql,
    Redis,
    Mongo,
    Nginx,
}

use Lenguaje::*;

/// (variables de entorno, partes del nombre, lenguaje). El orden importa: lo más específico primero
/// (una imagen de Python puede traer también variables de otras herramientas).
const REGLAS: [(&[&str], &[&str], Lenguaje); 13] = [
    (&["PG_MAJOR", "PG_VERSION"], &["postgres", "postgis", "timescale"], Postgres),
    (&["MYSQL_MAJOR", "MYSQL_VERSION", "MARIADB_VERSION"], &["mysql", "mariadb"], Mysql),
    (&["REDIS_VERSION"], &["redis", "valkey"], Redis),
    (&["MONGO_VERSION", "MONGO_MAJOR"], &["mongo"], Mongo),
    (&["NGINX_VERSION"], &["nginx"], Nginx),
    (&["PYTHON_VERSION"], &["python", "django", "fastapi", "flask"], Python),
    (&["NODE_VERSION", "YARN_VERSION", "BUN_INSTALL"], &["node", "bun", "deno", "next"], Node),
    (&["GOLANG_VERSION"], &["golang"], Go),
    (&["RUST_VERSION", "RUSTUP_HOME"], &["rust"], Rust),
    (&["JAVA_VERSION", "JAVA_HOME"], &["openjdk", "java", "temurin", "maven", "gradle"], Java),
    (&["DOTNET_VERSION", "ASPNET_VERSION"], &["dotnet", "aspnet"], Dotnet),
    (&["PHP_VERSION"], &["php", "laravel", "wordpress"], Php),
    (&["RUBY_VERSION"], &["ruby", "rails"], Ruby),
];

pub fn detectar(nombre: &str, env: &[String]) -> Option<Lenguaje> {
    let tiene = |v: &str| env.iter().any(|e| e.split('=').next() == Some(v));
    if let Some(&(_, _, l)) = REGLAS.iter().find(|(vars, _, _)| vars.iter().any(|v| tiene(v))) {
        return Some(l);
    }
    let n = nombre.to_ascii_lowercase();
    REGLAS.iter().find(|(_, partes, _)| partes.iter().any(|p| n.contains(p))).map(|&(_, _, l)| l)
}

/// El logo (trazo en una caja de 24×24) y su color sobre fondo negro. Sin lenguaje, o si un logo no se pudiera
/// leer, va el de Docker. Cada logo se lee una sola vez y se guarda.
pub fn logo(l: Option<Lenguaje>) -> Option<(&'static Path, Rgba)> {
    use crate::logos_datos as d;
    static CAMINOS: [OnceLock<Option<Path>>; 14] = [const { OnceLock::new() }; 14];
    let (i, trazo, color): (usize, &str, Rgba) = match l {
        Some(Python) => (0, d::PYTHON, [75, 139, 190, 255]),
        Some(Node) => (1, d::NODE, [95, 160, 78, 255]),
        Some(Go) => (2, d::GO, [0, 173, 216, 255]),
        Some(Rust) => (3, d::RUST, [222, 165, 132, 255]),
        Some(Java) => (4, d::JAVA, [237, 139, 0, 255]),
        Some(Dotnet) => (5, d::DOTNET, [140, 110, 235, 255]),
        Some(Php) => (6, d::PHP, [136, 146, 191, 255]),
        Some(Ruby) => (7, d::RUBY, [230, 70, 60, 255]),
        Some(Postgres) => (8, d::POSTGRES, [90, 150, 215, 255]),
        Some(Mysql) => (9, d::MYSQL, [70, 150, 200, 255]),
        Some(Redis) => (10, d::REDIS, [255, 68, 56, 255]),
        Some(Mongo) => (11, d::MONGO, [71, 162, 72, 255]),
        Some(Nginx) => (12, d::NGINX, [0, 170, 70, 255]),
        None => (13, d::DOCKER, [36, 150, 237, 255]),
    };
    match CAMINOS[i].get_or_init(|| crate::svg::camino(trazo)) {
        Some(p) => Some((p, color)),
        None if l.is_some() => logo(None),
        None => None,
    }
}

/// `docker inspect` de varios objetos a la vez: id completo → variables de entorno.
pub fn entornos(args: &[&str]) -> Vec<(String, String, Vec<String>)> {
    let Some(o) = crate::sistema::oculto("docker", args) else { return vec![] };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let mut partes = l.splitn(3, '|');
            let id = partes.next()?.trim_start_matches("sha256:").to_string();
            let imagen = partes.next()?.to_string();
            let env: Vec<String> = serde_json::from_str(partes.next()?).unwrap_or_default();
            Some((id, imagen, env))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn e(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn por_variables() {
        assert_eq!(detectar("semaforo-real-api", &e(&["PATH=/usr/bin", "PYTHON_VERSION=3.12.4"])), Some(Python));
        assert_eq!(detectar("mi-web", &e(&["NODE_VERSION=20", "YARN_VERSION=1.22"])), Some(Node));
        assert_eq!(detectar("db", &e(&["PG_MAJOR=16", "PG_VERSION=16.4"])), Some(Postgres));
    }

    #[test]
    fn por_nombre_si_no_hay_variables() {
        assert_eq!(detectar("redis:7-alpine", &[]), Some(Redis));
        assert_eq!(detectar("golang:1.23", &[]), Some(Go));
        assert_eq!(detectar("alpine:latest", &[]), None);
    }
}
