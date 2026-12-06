// Sin consola: el vigilante corre de fondo y el panel es una barra flotante.
#![windows_subsystem = "windows"]

mod config;
mod datos;
mod dibujo;
mod panel;
mod sistema;
mod tareas;
mod ui;
mod vigilante;
mod vistas;

fn main() {
    match std::env::args().nth(1).as_deref() {
        // La barra: la abre el vigilante cuando Docker Desktop está abierto.
        Some("--panel") => {
            if sistema::instancia_unica("Local\\VigiaDockerPanel") {
                panel::correr();
            }
        }
        // Lo corre la tarea programada, con permisos de administrador (diskpart los pide).
        Some("--compactar") => tareas::compactar(),
        Some("--instalar") => tareas::instalar(),
        Some("--desinstalar") => tareas::desinstalar(),
        // Sin argumentos: el vigilante (arranca con Windows).
        _ => {
            if sistema::instancia_unica("Local\\VigiaDockerVigilante") {
                vigilante::correr();
            }
        }
    }
}
