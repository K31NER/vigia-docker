// Sin consola: el vigilante corre de fondo y el notch es una ventana flotante.
#![windows_subsystem = "windows"]

mod config;
mod datos;
mod dibujo;
mod eventos;
mod lenguajes;
mod logos_datos;
mod panel;
mod sistema;
mod svg;
mod tareas;
mod ui;
mod vigilante;
mod vistas;

fn main() {
    match std::env::args().nth(1).as_deref() {
        // El notch: lo abre el vigilante y queda siempre (dormido con Docker apagado).
        Some("--panel") => {
            // Las pruebas (VIGIA_VOLCAR) pueden correr junto al notch instalado.
            let candado = if std::env::var_os("VIGIA_VOLCAR").is_some() { r"Local\VigiaDockerPrueba" } else { r"Local\VigiaDockerPanel" };
            if sistema::instancia_unica(candado) {
                panel::correr();
            }
        }
        // Lo corre la tarea programada, con permisos de administrador (diskpart los pide).
        Some("--compactar") => tareas::compactar(),
        Some("--instalar") => tareas::instalar(),
        Some("--desinstalar") => tareas::desinstalar(),
        // Sin argumentos: el vigilante (arranca con Windows).
        _ => {
            if sistema::instancia_unica(r"Local\VigiaDockerVigilante") {
                vigilante::correr();
            } else {
                // Doble clic con el vigilante ya corriendo: que vuelva a mostrar el notch.
                sistema::pedir_mostrar();
            }
        }
    }
}
