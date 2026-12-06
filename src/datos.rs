//! Lo que el notch muestra y las órdenes que manda a Docker. Todo corre en un hilo aparte.

use crate::config;
use crate::lenguajes::{self, Lenguaje};
use crate::sistema;
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Accion {
    LimpiarCache,
    LimpiarImagenes,
    CerrarYCompactar,
    /// Cerrar Docker sin compactar.
    Cerrar,
    Permiso,
    Encender,
    /// Pasó tope + margen: limpiar caché, avisar a Windows del espacio libre y cerrar Docker para compactar.
    ReiniciarYCompactar,
    /// Despierta al hilo para pedir la lista de contenedores ya.
    Refrescar,
    /// `docker start|stop|restart` sobre uno o varios contenedores.
    Contenedores(Vec<String>, &'static str),
    /// Ya se vieron los avisos de contenedores caídos.
    Entendido,
    /// `docker rmi` (solo imágenes sin uso).
    BorrarImagen(String),
    /// `docker volume rm` (solo sin uso y sin candado).
    BorrarVolumen(String),
    /// `docker network rm` (solo sin contenedores y que no sea de Docker).
    BorrarRed(String),
    /// Seguir los registros de un contenedor (id, título); None deja de seguirlos.
    VerRegistros(Option<(String, String)>),
}

#[derive(Clone)]
pub struct Imagen {
    pub id: String,
    pub nombre: String,
    pub tam: String,
    pub en_uso: bool,
    pub lenguaje: Option<Lenguaje>,
}

#[derive(Clone)]
pub struct Volumen {
    pub nombre: String,
    pub tam: String,
    pub en_uso: bool,
}

#[derive(Clone)]
pub struct Red {
    pub id: String,
    pub nombre: String,
    pub driver: String,
    pub en_uso: bool,
    /// bridge, host y none: son de Docker y no se pueden borrar.
    pub sistema: bool,
}

#[derive(Clone, Default)]
pub struct Espacio {
    pub imagenes: Vec<Imagen>,
    pub volumenes: Vec<Volumen>,
    pub redes: Vec<Red>,
}

/// Las últimas líneas de los registros de un contenedor.
#[derive(Clone)]
pub struct Registros {
    pub titulo: String,
    pub lineas: Vec<String>,
}

/// Un contenedor que terminó solo con error (o sin memoria).
#[derive(Clone)]
pub struct Caida {
    /// ID completo (los de `docker ps` son el comienzo de este).
    pub id: String,
    pub nombre: String,
    pub proyecto: Option<String>,
    pub codigo: String,
    pub oom: bool,
}

#[derive(Clone)]
pub struct Contenedor {
    pub id: String,
    pub nombre: String,
    pub proyecto: Option<String>,
    pub activo: bool,
    pub estado: &'static str,
    /// Puertos publicados en el equipo (se abren en el navegador).
    pub puertos: Vec<u16>,
    pub lenguaje: Option<Lenguaje>,
}

#[derive(Default, Clone)]
pub struct Datos {
    /// Docker Desktop abierto.
    pub docker: bool,
    pub vhdx: Option<u64>,
    pub usado: Option<u64>,
    pub ram: u64,
    pub ram_total: u64,
    pub cpu: f32,
    pub cache: Option<u64>,
    pub imagenes: Option<u64>,
    /// None mientras no se ha comprobado (no se muestra «Dar permiso» por un instante).
    pub tarea: Option<bool>,
    pub trabajando: Option<&'static str>,
    /// None hasta la primera lectura.
    pub contenedores: Option<Vec<Contenedor>>,
    /// Contenedores que se cayeron y aún no se han visto.
    pub caidas: Vec<Caida>,
    /// Imágenes y volúmenes (solo mientras se ve su pestaña).
    pub espacio: Option<Espacio>,
    /// Registros del contenedor que se está mirando.
    pub registros: Option<Registros>,
}

/// Imágenes y volúmenes con su tamaño, de mayor a menor (`docker system df -v`, menos de un segundo).
fn leer_espacio() -> Option<Espacio> {
    let o = sistema::oculto("docker", &["system", "df", "-v", "--format", "{{json .}}"])?;
    if !o.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
    let txt = |x: &serde_json::Value, k: &str| x.get(k).and_then(|s| s.as_str()).unwrap_or("").to_string();
    let lista = |k: &str| v.get(k).and_then(|l| l.as_array()).cloned().unwrap_or_default();
    let bytes = |t: &str| sistema::bytes_de(t).unwrap_or(0);
    let mut imagenes: Vec<Imagen> = lista("Images")
        .iter()
        .map(|i| {
            let (repo, tag, id) = (txt(i, "Repository"), txt(i, "Tag"), txt(i, "ID"));
            let nombre = if repo == "<none>" || repo.is_empty() {
                format!("sin nombre ({})", id.trim_start_matches("sha256:").chars().take(12).collect::<String>())
            } else {
                format!("{repo}:{tag}")
            };
            Imagen { id, nombre, tam: txt(i, "Size"), en_uso: txt(i, "Containers") != "0", lenguaje: None }
        })
        .collect();
    imagenes.sort_by_key(|i| std::cmp::Reverse(bytes(&i.tam)));
    // El lenguaje de todas las imágenes en una sola consulta.
    let mut args = vec!["image", "inspect", "--format", "{{.Id}}|{{index .RepoTags 0}}|{{json .Config.Env}}"];
    let ids: Vec<String> = imagenes.iter().map(|i| i.id.trim_start_matches("sha256:").to_string()).collect();
    args.extend(ids.iter().map(String::as_str));
    if !ids.is_empty() {
        let entornos = lenguajes::entornos(&args);
        for img in &mut imagenes {
            let corto = img.id.trim_start_matches("sha256:");
            if let Some((_, _, env)) = entornos.iter().find(|(id, _, _)| !corto.is_empty() && id.starts_with(corto)) {
                img.lenguaje = lenguajes::detectar(&img.nombre, env);
            }
        }
    }
    let mut volumenes: Vec<Volumen> = lista("Volumes")
        .iter()
        .map(|x| Volumen { nombre: txt(x, "Name"), tam: txt(x, "Size"), en_uso: txt(x, "Links") != "0" })
        .collect();
    volumenes.sort_by_key(|x| std::cmp::Reverse(bytes(&x.tam)));
    Some(Espacio { imagenes, volumenes, redes: leer_redes() })
}

/// Redes y si algún contenedor (aunque esté detenido) está conectado a cada una.
fn leer_redes() -> Vec<Red> {
    let usadas: HashSet<String> = sistema::oculto("docker", &["ps", "-a", "--format", "{{.Networks}}"])
        .map(|o| String::from_utf8_lossy(&o.stdout).split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).map(str::to_string).collect())
        .unwrap_or_default();
    let Some(o) = sistema::oculto("docker", &["network", "ls", "--format", "{{json .}}"]) else { return vec![] };
    let mut redes: Vec<Red> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .map(|v| {
            let txt = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let nombre = txt("Name");
            Red {
                id: txt("ID"),
                en_uso: usadas.contains(&nombre),
                sistema: matches!(nombre.as_str(), "bridge" | "host" | "none"),
                driver: txt("Driver"),
                nombre,
            }
        })
        .collect();
    // Las propias primero, las de Docker al final.
    redes.sort_by(|a, b| (a.sistema, &a.nombre).cmp(&(b.sistema, &b.nombre)));
    redes
}

/// Quita los códigos de color de la terminal («\x1b[32m…»).
fn sin_ansi(s: &str) -> String {
    let mut fuera = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            if it.peek() == Some(&'[') {
                it.next();
                // Hasta la letra que cierra la secuencia.
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            fuera.push(c);
        }
    }
    fuera
}

/// Últimas 200 líneas de un contenedor, salida normal y de errores juntas y en orden.
fn leer_registros(id: &str) -> Option<Vec<String>> {
    use std::io::Read;
    let (mut lector, escritor) = std::io::pipe().ok()?;
    let mut hijo = sistema::orden("docker")
        .args(["logs", "--tail", "200", id])
        .stdin(std::process::Stdio::null())
        .stdout(escritor.try_clone().ok()?)
        .stderr(escritor)
        .spawn()
        .ok()?;
    // La orden (con sus copias del extremo de escritura) ya se soltó: la lectura termina cuando docker termina.
    let mut buf = Vec::new();
    lector.read_to_end(&mut buf).ok()?;
    hijo.wait().ok()?;
    Some(String::from_utf8_lossy(&buf).lines().map(sin_ansi).collect())
}

/// «0.0.0.0:8800->8000/tcp, [::]:8800->8000/tcp» → [8800].
fn puertos(texto: &str) -> Vec<u16> {
    let mut v: Vec<u16> = texto
        .split(", ")
        .filter_map(|p| p.split_once("->"))
        .filter(|(_, destino)| destino.ends_with("/tcp"))
        .filter_map(|(origen, _)| origen.rsplit(':').next()?.parse().ok())
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Contenedores agrupados por proyecto de compose; los sueltos van al final.
pub fn grupos(c: &[Contenedor]) -> Vec<(String, Vec<usize>)> {
    let mut g: BTreeMap<(bool, String), Vec<usize>> = BTreeMap::new();
    for (i, x) in c.iter().enumerate() {
        let clave = match &x.proyecto {
            Some(p) => (false, p.clone()),
            None => (true, "Sin proyecto".to_string()),
        };
        g.entry(clave).or_default().push(i);
    }
    g.into_iter().map(|((_, n), v)| (n, v)).collect()
}

fn estado(s: &str) -> &'static str {
    match s {
        "running" => "Activo",
        "exited" => "Detenido",
        "paused" => "En pausa",
        "restarting" => "Reiniciando",
        "created" => "Creado",
        "dead" => "Caído",
        _ => "Otro",
    }
}

fn leer_contenedores() -> Option<Vec<Contenedor>> {
    let o = sistema::oculto("docker", &["ps", "-a", "--format", "{{json .}}"])?;
    if !o.status.success() {
        return None;
    }
    let mut lista: Vec<Contenedor> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .map(|v| {
            let txt = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let etiquetas = txt("Labels");
            let etiqueta = |k: &str| {
                etiquetas.split(',').find_map(|e| e.strip_prefix(k).and_then(|r| r.strip_prefix('='))).map(str::to_string)
            };
            let proyecto = etiqueta("com.docker.compose.project");
            let nombre = etiqueta("com.docker.compose.service").unwrap_or_else(|| txt("Names"));
            Contenedor {
                id: txt("ID"),
                nombre,
                proyecto,
                activo: txt("State") == "running",
                estado: estado(&txt("State")),
                puertos: puertos(&txt("Ports")),
                lenguaje: None,
            }
        })
        .collect();
    lista.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    Some(lista)
}

/// CPU y RAM cada 3 s (baratas); los contenedores solo mientras se ven; el disco por dentro cada 10 min.
pub fn trabajador(datos: Arc<Mutex<Datos>>, rx: Receiver<Accion>, ver_contenedores: Arc<AtomicBool>, ver_espacio: Arc<AtomicBool>, avisar: fn()) {
    let nucleos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let mut ultima_medida: Option<Instant> = None;
    let mut ultima_tarea: Option<Instant> = None;
    // Para la CPU: tiempo de CPU de WSL entre dos lecturas.
    let mut previo: Option<(u64, Instant)> = None;
    let total = sistema::memoria_total();
    // Escucha de eventos (contenedores caídos): un hilo mientras Docker responde.
    let escuchando = Arc::new(AtomicBool::new(false));
    // Imágenes y volúmenes: al abrir la pestaña, tras borrar algo y cada 30 s mientras se ve.
    let mut ultimo_espacio: Option<Instant> = None;
    // Contenedor cuyos registros se siguen (se releen cada vuelta mientras la ventana está abierta).
    let mut registros_de: Option<(String, String)> = None;
    // Lenguaje de cada contenedor (id corto → lenguaje): se consulta una vez por contenedor nuevo.
    let mut lenguaje_de: std::collections::HashMap<String, Option<Lenguaje>> = std::collections::HashMap::new();
    let cambiar = |f: &dyn Fn(&mut Datos)| {
        if let Ok(mut d) = datos.lock() {
            f(&mut d);
        }
        avisar();
    };
    loop {
        let accion = rx.recv_timeout(Duration::from_secs(3)).ok();
        let (mut ram, mut tiempo, mut docker) = (0u64, 0u64, false);
        for pr in sistema::procesos() {
            if pr.nombre.to_ascii_lowercase().starts_with("vmmem") {
                ram += pr.memoria;
                tiempo += pr.tiempo;
            }
            docker |= sistema::es_docker(&pr.nombre);
        }
        let ahora = Instant::now();
        let cpu = match previo {
            Some((t, cuando)) if tiempo >= t => {
                let pared = ahora.duration_since(cuando).as_secs_f32() * 1e7;
                (tiempo - t) as f32 / (pared * nucleos) * 100.0
            }
            _ => 0.0,
        };
        previo = Some((tiempo, ahora));
        let vhdx = sistema::tam_vhdx();
        cambiar(&|d| {
            d.docker = docker;
            d.ram = ram;
            d.ram_total = total;
            d.cpu = cpu.clamp(0.0, 100.0);
            d.vhdx = vhdx;
            if !docker {
                d.contenedores = None;
                d.caidas.clear();
            }
        });
        if docker
            && !escuchando.load(Ordering::Relaxed)
            && let Some(tuberia) = crate::eventos::conectar()
        {
            escuchando.store(true, Ordering::Relaxed);
            let (d, e) = (datos.clone(), escuchando.clone());
            std::thread::spawn(move || {
                crate::eventos::escuchar(tuberia, d, avisar);
                e.store(false, Ordering::Relaxed);
            });
        }
        if ultima_tarea.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            let t = sistema::tarea_instalada();
            cambiar(&|d| d.tarea = Some(t));
            ultima_tarea = Some(Instant::now());
        }

        if let Some(a) = accion {
            let orden: Option<(&'static str, Vec<String>)> = match a {
                Accion::LimpiarCache => Some(("Borrando la caché de compilación", vec!["builder".into(), "prune".into(), "-a".into(), "-f".into()])),
                Accion::LimpiarImagenes => Some(("Borrando imágenes sin uso", vec!["image".into(), "prune".into(), "-a".into(), "-f".into()])),
                Accion::CerrarYCompactar => {
                    config::cambiar_estado(|e| {
                        e.forzar = true;
                        e.saltar = false;
                    });
                    Some(("Cerrando Docker", vec!["desktop".into(), "stop".into()]))
                }
                Accion::Cerrar => {
                    config::cambiar_estado(|e| {
                        e.saltar = true;
                        e.forzar = false;
                    });
                    Some(("Cerrando Docker", vec!["desktop".into(), "stop".into()]))
                }
                Accion::Encender => Some(("Encendiendo Docker", vec!["desktop".into(), "start".into()])),
                Accion::ReiniciarYCompactar => {
                    cambiar(&|d| d.trabajando = Some("Preparando la compactación"));
                    sistema::oculto("docker", &["builder", "prune", "-a", "-f"]);
                    sistema::recortar();
                    let corriendo: Vec<String> = sistema::oculto("docker", &["ps", "-q"])
                        .map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().map(str::to_string).collect())
                        .unwrap_or_default();
                    config::cambiar_estado(|e| {
                        e.forzar = true;
                        e.reabrir = true;
                        e.contenedores_a_reabrir = corriendo.clone();
                    });
                    Some(("Cerrando Docker para compactar", vec!["desktop".into(), "stop".into()]))
                }
                Accion::BorrarImagen(id) => {
                    ultimo_espacio = None;
                    Some(("Borrando la imagen", vec!["rmi".into(), id]))
                }
                Accion::BorrarVolumen(nombre) => {
                    ultimo_espacio = None;
                    // El candado se vuelve a mirar aquí, no solo en la interfaz.
                    let cfg: config::Config = config::leer("config.json");
                    (!config::protegido(&cfg, &nombre)).then(|| ("Borrando el volumen", vec!["volume".into(), "rm".into(), nombre]))
                }
                Accion::BorrarRed(id) => {
                    ultimo_espacio = None;
                    Some(("Borrando la red", vec!["network".into(), "rm".into(), id]))
                }
                Accion::VerRegistros(cual) => {
                    registros_de = cual;
                    if registros_de.is_none() {
                        cambiar(&|d| d.registros = None);
                    }
                    None
                }
                Accion::Entendido => {
                    cambiar(&|d| d.caidas.clear());
                    None
                }
                Accion::Contenedores(ids, op) => {
                    if op != "stop" {
                        // Volver a levantarlo es darse por enterado.
                        cambiar(&|d| d.caidas.retain(|c| !ids.iter().any(|i| c.id.starts_with(i.as_str()))));
                    }
                    let texto = match op {
                        "start" => "Iniciando",
                        "stop" => "Deteniendo",
                        _ => "Reiniciando",
                    };
                    Some((texto, std::iter::once(op.to_string()).chain(ids).collect()))
                }
                Accion::Permiso => {
                    sistema::como_admin("--instalar");
                    ultima_tarea = Some(Instant::now() - Duration::from_secs(50));
                    None
                }
                Accion::Refrescar => None,
            };
            if let Some((texto, args)) = orden {
                cambiar(&|d| d.trabajando = Some(texto));
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                sistema::oculto("docker", &args);
                cambiar(&|d| d.trabajando = None);
                if args.first() != Some(&"start") && args.first() != Some(&"stop") && args.first() != Some(&"restart") {
                    ultima_medida = None;
                }
            }
        }

        if let Some((id, titulo)) = &registros_de
            && docker
            && let Some(lineas) = leer_registros(id)
        {
            let r = Registros { titulo: titulo.clone(), lineas };
            cambiar(&|d| d.registros = Some(r.clone()));
        }
        let viendo_espacio = docker && ver_espacio.load(Ordering::Relaxed);
        if viendo_espacio && ultimo_espacio.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            if let Some(e) = leer_espacio() {
                cambiar(&|d| d.espacio = Some(e.clone()));
            }
            ultimo_espacio = Some(Instant::now());
        }
        if !viendo_espacio {
            ultimo_espacio = None;
        }
        if docker && ver_contenedores.load(Ordering::Relaxed)
            && let Some(mut lista) = leer_contenedores()
        {
            let nuevos: Vec<String> = lista.iter().filter(|c| !lenguaje_de.contains_key(&c.id)).map(|c| c.id.clone()).collect();
            if !nuevos.is_empty() {
                let mut args = vec!["inspect", "--format", "{{.Id}}|{{.Config.Image}}|{{json .Config.Env}}"];
                args.extend(nuevos.iter().map(String::as_str));
                let entornos = lenguajes::entornos(&args);
                for id in nuevos {
                    let l = entornos.iter().find(|(largo, _, _)| largo.starts_with(&id)).and_then(|(_, img, env)| lenguajes::detectar(img, env));
                    lenguaje_de.insert(id, l);
                }
            }
            for c in &mut lista {
                c.lenguaje = lenguaje_de.get(&c.id).copied().flatten();
            }
            cambiar(&|d| d.contenedores = Some(lista.clone()));
        }
        if docker && ultima_medida.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) && sistema::motor_listo() {
            cambiar(&|d| d.trabajando = Some("Midiendo el disco"));
            let usado = sistema::recortar();
            let (cache, imagenes) = sistema::recuperable_docker();
            cambiar(&|d| {
                d.trabajando = None;
                if usado.is_some() {
                    d.usado = usado;
                }
                d.cache = cache;
                d.imagenes = imagenes;
            });
            if let Some(u) = usado {
                config::cambiar_estado(|e| {
                    e.usado = Some(u);
                    e.usado_cuando = config::ahora();
                });
            }
            ultima_medida = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn puertos_publicados() {
        assert_eq!(super::puertos("0.0.0.0:8800->8000/tcp, [::]:8800->8000/tcp"), vec![8800]);
        assert_eq!(super::puertos("0.0.0.0:5432->5432/tcp, 0.0.0.0:80->80/tcp"), vec![80, 5432]);
        assert_eq!(super::puertos("5432/tcp"), Vec::<u16>::new());
        assert_eq!(super::puertos("0.0.0.0:53->53/udp"), Vec::<u16>::new());
        assert_eq!(super::puertos(""), Vec::<u16>::new());
    }
}
