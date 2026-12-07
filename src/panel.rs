//! El notch: ventana nativa de Windows con transparencia por píxel (UpdateLayeredWindow), arriba en el centro.
//! Aquí solo va la ventana: forma, animación, desplazamiento y clics. Lo que se dibuja está en `vistas`.
//! Solo se redibuja cuando cambia algo (datos, ratón o animación).

use crate::config::{self, Config, Estado};
use crate::datos::{self, Accion, Datos};
use crate::dibujo::{Fuentes, Pintor, borde_notch, notch};
use crate::sistema;
use crate::ui::*;
use crate::vistas::{self, ALTO_FILA, ANCHO_FILA, Vista, dialogo, dormido};
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_skia::{FillRule, IntSize, Mask, Paint, Pixmap, Stroke, Transform};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const FILETE: f32 = 14.0;
const ANCHO_ABIERTA: f32 = 400.0;
const ANCHO_DORMIDA_ABIERTA: f32 = 300.0;
const MARGEN: f32 = 20.0;
/// Donde empieza el contenido bajo la fila y el selector de pestañas.
const CUERPO: f32 = ALTO_FILA + 46.0;

const WM_DATOS: u32 = WM_APP + 1;
const RELOJ: usize = 1;
const RELOJ_CUENTA: usize = 2;
/// Con Docker abierto, la fila de indicadores vuelve sola a la pastilla al salir el ratón.
const RELOJ_PASTILLA: usize = 3;
const ATAJO: i32 = 1;
/// Quita el «¿Borrar?» sin confirmar y el «Copiado».
const RELOJ_EXPIRA: usize = 4;
const CONFIRMAR: Duration = Duration::from_secs(4);
/// Aviso antes de reiniciar Docker para compactar.
const ESPERA_REINICIO: Duration = Duration::from_secs(60);
static VENTANA: AtomicIsize = AtomicIsize::new(0);

struct App {
    datos: Arc<Mutex<Datos>>,
    tx: Sender<Accion>,
    ver_contenedores: Arc<AtomicBool>,
    cfg: Config,
    estado: Estado,
    estado_leido: Instant,
    fuentes: Fuentes,
    escala: f32,
    pantalla: (i32, i32),
    abierto: bool,
    /// Con Docker abierto y la tarjeta cerrada: pastilla (true) o fila de indicadores (false).
    compacto: bool,
    pestana: Pestana,
    /// Dentro de Ajustes › Notch.
    sub_notch: bool,
    expandidos: HashSet<String>,
    desplazamiento: f32,
    ancho: f32,
    alto: f32,
    apertura: f32,
    tick: Instant,
    animando: bool,
    encima: Option<Zona>,
    zonas: Zonas,
    siguiendo: bool,
    /// Cuándo se reinicia Docker para compactar (cuenta atrás en marcha).
    reinicio_en: Option<Instant>,
    /// Cancelado por el usuario: no vuelve a avisar hasta que el disco baje del umbral.
    reinicio_cancelado: bool,
    icono: Pixmap,
    /// Ventana de aviso en el centro de la pantalla (0 = cerrada).
    dialogo: isize,
    dialogo_zonas: Zonas,
    dialogo_encima: Option<Zona>,
    dialogo_siguiendo: bool,
    ver_espacio: Arc<AtomicBool>,
    /// Botón de borrar que espera el segundo clic.
    confirmar: Option<(Zona, Instant)>,
    /// Ventana de registros (0 = cerrada).
    registros: isize,
    registros_abiertos: bool,
    registros_zonas: Zonas,
    registros_encima: Option<Zona>,
    registros_siguiendo: bool,
    registros_desplazamiento: f32,
    /// Pegados al final (como `tail -f`) hasta que se sube con la rueda.
    registros_abajo: bool,
    copiado: Option<Instant>,
    /// Primera fila visible de cada lista con scroll (contenedores, imágenes, volúmenes).
    inicios: std::cell::Cell<[usize; 4]>,
    /// Imágenes, volúmenes o redes en Espacio.
    seccion: usize,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn avisar_ventana() {
    let h = VENTANA.load(Ordering::SeqCst);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_DATOS, 0, 0) };
    }
}

pub fn correr() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let datos = Arc::new(Mutex::new(Datos { docker: true, ..Default::default() }));
    let ver_contenedores = Arc::new(AtomicBool::new(false));
    let ver_espacio = Arc::new(AtomicBool::new(false));
    let (tx, rx) = channel();
    let (d, v, ve) = (datos.clone(), ver_contenedores.clone(), ver_espacio.clone());
    std::thread::spawn(move || datos::trabajador(d, rx, v, ve, avisar_ventana));

    let abierto = std::env::var_os("VIGIA_ABIERTO").is_some();
    let app = App {
        datos,
        tx,
        ver_contenedores,
        cfg: config::leer("config.json"),
        estado: config::leer("estado.json"),
        estado_leido: Instant::now(),
        fuentes: Fuentes::cargar(),
        escala: 1.0,
        pantalla: (1920, 1080),
        abierto,
        compacto: false,
        sub_notch: std::env::var_os("VIGIA_SUB").is_some(),
        pestana: match std::env::var("VIGIA_PESTANA").as_deref() {
            Ok("contenedores") => Pestana::Contenedores,
            Ok("ajustes") => Pestana::Ajustes,
            Ok("espacio") => Pestana::Espacio,
            _ => Pestana::Resumen,
        },
        expandidos: std::env::var("VIGIA_GRUPOS").map(|g| g.split(',').map(str::to_string).collect()).unwrap_or_default(),
        desplazamiento: 0.0,
        ancho: dormido::ANCHO,
        alto: dormido::ALTO,
        apertura: 0.0,
        tick: Instant::now(),
        animando: false,
        encima: None,
        zonas: vec![],
        siguiendo: false,
        reinicio_en: None,
        reinicio_cancelado: false,
        icono: Pixmap::from_vec(include_bytes!("../assets/icono-128.rgba").to_vec(), IntSize::from_wh(128, 128).expect("tamaño"))
            .expect("ícono"),
        dialogo: 0,
        dialogo_zonas: vec![],
        dialogo_encima: None,
        dialogo_siguiendo: false,
        ver_espacio,
        confirmar: None,
        registros: 0,
        registros_abiertos: std::env::var_os("VIGIA_REGISTROS").is_some(),
        registros_zonas: vec![],
        registros_encima: None,
        registros_siguiendo: false,
        registros_desplazamiento: 0.0,
        registros_abajo: true,
        copiado: None,
        inicios: std::cell::Cell::new([0; 4]),
        seccion: std::env::var("VIGIA_SECCION").ok().and_then(|s| s.parse().ok()).unwrap_or(0),
    };
    let mut app = app;
    // VIGIA_REGISTROS=id: abre los registros de ese contenedor (pruebas).
    if let Ok(id) = std::env::var("VIGIA_REGISTROS")
        && !id.is_empty()
    {
        let _ = app.tx.send(Accion::VerRegistros(Some((id, "prueba".into()))));
    }
    app.compacto = app.cfg.pastilla && std::env::var_os("VIGIA_FILA").is_none();
    APP.with(|a| *a.borrow_mut() = Some(app));

    unsafe {
        let instancia = GetModuleHandleW(std::ptr::null());
        let clase: Vec<u16> = "VigiaDockerNotch\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(procedimiento),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instancia,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: clase.as_ptr(),
        };
        RegisterClassW(&wc);
        let clase_dialogo: Vec<u16> = "VigiaDockerDialogo\0".encode_utf16().collect();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedimiento_dialogo), lpszClassName: clase_dialogo.as_ptr(), ..wc });
        let clase_registros: Vec<u16> = "VigiaDockerRegistros\0".encode_utf16().collect();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedimiento_registros), lpszClassName: clase_registros.as_ptr(), ..wc });
        let titulo: Vec<u16> = "Vigía Docker\0".encode_utf16().collect();
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            clase.as_ptr(),
            titulo.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instancia,
            std::ptr::null(),
        );
        VENTANA.store(hwnd as isize, Ordering::SeqCst);
        // Ctrl + Alt + D (si otro programa ya lo tiene, simplemente no hay atajo).
        if std::env::var_os("VIGIA_VOLCAR").is_none() {
            RegisterHotKey(hwnd, ATAJO, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(b'D'));
        }
        medir_pantalla();
        con_app(|a| a.pintar(hwnd));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn con_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn medir_pantalla() {
    let (w, h, dpi) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), GetDpiForSystem()) };
    con_app(|a| {
        a.pantalla = (w, h);
        a.escala = dpi as f32 / 96.0;
    });
}

unsafe extern "system" fn procedimiento(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let punto = |lp: LPARAM| ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32);
    match msg {
        WM_TIMER if wp == RELOJ_EXPIRA => {
            unsafe { KillTimer(hwnd, RELOJ_EXPIRA) };
            con_app(|a| a.pintar(hwnd));
            0
        }
        WM_TIMER if wp == RELOJ_PASTILLA => {
            unsafe { KillTimer(hwnd, RELOJ_PASTILLA) };
            con_app(|a| {
                if !a.abierto && a.encima.is_none() && a.cfg.pastilla {
                    a.compacto = true;
                }
                a.pintar(hwnd);
            });
            0
        }
        // Atajo global: abre la tarjeta o la cierra.
        WM_HOTKEY => {
            con_app(|a| {
                a.abierto = !a.abierto;
                a.compacto = false;
                a.desplazamiento = 0.0;
                if !a.abierto && a.cfg.pastilla {
                    unsafe { SetTimer(hwnd, RELOJ_PASTILLA, a.cfg.pastilla_seg.clamp(1, 60) * 1000, None) };
                }
                a.pintar(hwnd);
            });
            0
        }
        WM_DATOS | WM_TIMER => {
            con_app(|a| a.pintar(hwnd));
            0
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            medir_pantalla();
            con_app(|a| a.pintar(hwnd));
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = punto(lp);
            con_app(|a| {
                if !a.siguiendo {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    unsafe { TrackMouseEvent(&mut t) };
                    a.siguiendo = true;
                    unsafe { KillTimer(hwnd, RELOJ_PASTILLA) };
                }
                let z = a.zona(x / a.escala, y / a.escala);
                if z != a.encima {
                    a.encima = z;
                    a.pintar(hwnd);
                }
            });
            0
        }
        WM_MOUSEWHEEL => {
            let pasos = ((wp >> 16) & 0xffff) as i16 as f32 / 120.0;
            // La rueda trae el punto en coordenadas de pantalla.
            let mut punto = POINT { x: (lp & 0xffff) as i16 as i32, y: ((lp >> 16) & 0xffff) as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut punto) };
            con_app(|a| {
                if a.abierto {
                    // Sobre una lista: se mueve la lista, fila a fila; si no, la tarjeta.
                    if let Some(i) = a.lista(punto.x as f32 / a.escala, punto.y as f32 / a.escala) {
                        let mut inicios = a.inicios.get();
                        inicios[i] = (inicios[i] as i64 - pasos.round() as i64).max(0) as usize;
                        a.inicios.set(inicios);
                    } else {
                        a.desplazamiento -= pasos * 48.0;
                    }
                    a.pintar(hwnd);
                }
            });
            0
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            con_app(|a| {
                a.siguiendo = false;
                if !a.abierto && !a.compacto && a.cfg.pastilla {
                    unsafe { SetTimer(hwnd, RELOJ_PASTILLA, a.cfg.pastilla_seg.clamp(1, 60) * 1000, None) };
                }
                if a.encima.take().is_some() {
                    a.pintar(hwnd);
                }
            });
            0
        }
        WM_SETCURSOR => {
            if con_app(|a| a.encima.is_some()).unwrap_or(false) {
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                return 1;
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_LBUTTONUP => {
            let (x, y) = punto(lp);
            con_app(|a| {
                if let Some(z) = a.zona(x / a.escala, y / a.escala) {
                    a.tocar(z, hwnd);
                }
            });
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_CLOSE => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// El contenido de la tarjeta según el estado de Docker y la pestaña.
fn cuerpo(p: &mut Pintor, t: &mut Toque, v: &Vista, pestana: Pestana, x: f32, w: f32, y: f32) -> f32 {
    if !v.d.docker {
        return dormido::dibujar(p, t, v, x, w, y);
    }
    match pestana {
        Pestana::Resumen => vistas::resumen::dibujar(p, t, v, x, w, y),
        Pestana::Contenedores => vistas::contenedores::dibujar(p, t, v, x, w, y),
        Pestana::Espacio => vistas::espacio::dibujar(p, t, v, x, w, y),
        Pestana::Ajustes => vistas::ajustes::dibujar(p, t, v, x, w, y),
    }
}

impl App {
    fn zona(&self, x: f32, y: f32) -> Option<Zona> {
        // Las últimas en agregarse están encima. Las zonas de las listas solo sirven a la rueda.
        self.zonas.iter().rev().find(|(c, z)| c.tiene(x, y) && !matches!(z, Zona::Lista(_))).map(|(_, z)| *z)
    }

    /// La lista con scroll bajo el punto (para la rueda).
    fn lista(&self, x: f32, y: f32) -> Option<usize> {
        self.zonas.iter().rev().find_map(|(c, z)| match z {
            Zona::Lista(i) if c.tiene(x, y) => Some(*i),
            _ => None,
        })
    }

    fn guardar_cfg(&self) {
        config::guardar("config.json", &self.cfg);
    }

    fn tocar(&mut self, z: Zona, hwnd: HWND) {
        let d = self.datos.lock().map(|d| d.clone()).unwrap_or_default();
        let lista = d.contenedores.clone().unwrap_or_default();
        let grupos = datos::grupos(&lista);
        let ids_grupo = |gi: usize| -> Vec<String> {
            grupos.get(gi).map(|(_, v)| v.iter().map(|&i| lista[i].id.clone()).collect()).unwrap_or_default()
        };
        let id = |i: usize| -> Vec<String> { lista.get(i).map(|c| vec![c.id.clone()]).unwrap_or_default() };
        let enviar = |a: Accion| {
            let _ = self.tx.send(a);
        };
        match z {
            // Tres niveles con Docker abierto: pastilla → indicadores → tarjeta, y de vuelta en el mismo orden.
            Zona::Fila => {
                let docker = d.docker && std::env::var_os("VIGIA_DORMIDO").is_none();
                if docker && self.compacto && !self.abierto {
                    self.compacto = false;
                } else if self.abierto {
                    // De la tarjeta se baja a los indicadores; de ahí a la pastilla al quitar el ratón.
                    self.abierto = false;
                    self.sub_notch = false;
                } else {
                    self.abierto = true;
                }
                self.desplazamiento = 0.0;
            }
            Zona::Pestana(p) => {
                self.pestana = p;
                self.sub_notch = false;
                self.desplazamiento = 0.0;
            }
            Zona::Grupo(gi) => {
                if let Some((n, _)) = grupos.get(gi)
                    && !self.expandidos.remove(n)
                {
                    self.expandidos.insert(n.clone());
                }
            }
            Zona::GrupoIniciar(gi) => enviar(Accion::Contenedores(ids_grupo(gi), "start")),
            Zona::GrupoDetener(gi) => enviar(Accion::Contenedores(ids_grupo(gi), "stop")),
            Zona::Iniciar(i) => enviar(Accion::Contenedores(id(i), "start")),
            Zona::Detener(i) => enviar(Accion::Contenedores(id(i), "stop")),
            Zona::Reiniciar(i) => enviar(Accion::Contenedores(id(i), "restart")),
            Zona::Menos => {
                self.cfg.tope_gb = (self.cfg.tope_gb - 5.0).max(5.0);
                self.guardar_cfg();
            }
            Zona::Mas => {
                self.cfg.tope_gb = (self.cfg.tope_gb + 5.0).min(200.0);
                self.guardar_cfg();
            }
            Zona::Auto => {
                self.cfg.compactar_auto = !self.cfg.compactar_auto;
                self.guardar_cfg();
            }
            Zona::Permiso => enviar(Accion::Permiso),
            Zona::Cache => enviar(Accion::LimpiarCache),
            Zona::Imagenes => enviar(Accion::LimpiarImagenes),
            Zona::Compactar => enviar(Accion::CerrarYCompactar),
            Zona::Cerrar => enviar(Accion::Cerrar),
            Zona::Encender => enviar(Accion::Encender),
            Zona::Cancelar => {
                self.reinicio_en = None;
                self.reinicio_cancelado = true;
                unsafe { KillTimer(hwnd, RELOJ_CUENTA) };
            }
            Zona::CompactarYa => {
                self.reinicio_en = None;
                unsafe { KillTimer(hwnd, RELOJ_CUENTA) };
                self.reiniciar_y_compactar();
            }
            Zona::MargenMenos => {
                self.cfg.margen_gb = (self.cfg.margen_gb - 1.0).max(1.0);
                self.guardar_cfg();
            }
            Zona::MargenMas => {
                self.cfg.margen_gb = (self.cfg.margen_gb + 1.0).min(100.0);
                self.guardar_cfg();
            }
            Zona::ReinicioAuto => {
                self.cfg.reinicio_auto = !self.cfg.reinicio_auto;
                if !self.cfg.reinicio_auto {
                    self.reinicio_en = None;
                }
                self.guardar_cfg();
            }
            Zona::Notch => {
                self.sub_notch = true;
                self.desplazamiento = 0.0;
            }
            Zona::Atras => self.sub_notch = false,
            Zona::MostrarAlArrancar => {
                self.cfg.mostrar_al_arrancar = !self.cfg.mostrar_al_arrancar;
                self.guardar_cfg();
            }
            Zona::Pastilla => {
                self.cfg.pastilla = !self.cfg.pastilla;
                if !self.cfg.pastilla {
                    self.compacto = false;
                }
                self.guardar_cfg();
            }
            // De 1 en 1 hasta 10 s; luego de 5 en 5 hasta un minuto.
            Zona::SegMenos => {
                let s = self.cfg.pastilla_seg;
                self.cfg.pastilla_seg = if s > 10 { s - 5 } else { s.saturating_sub(1) }.max(1);
                self.guardar_cfg();
            }
            Zona::SegMas => {
                let s = self.cfg.pastilla_seg;
                self.cfg.pastilla_seg = if s >= 10 { s + 5 } else { s + 1 }.min(60);
                self.guardar_cfg();
            }
            Zona::Puerto(puerto) => abrir(&format!("http://localhost:{puerto}")),
            Zona::Entendido => enviar(Accion::Entendido),
            Zona::Lista(_) => {}
            Zona::Seccion(s) => {
                self.seccion = s;
                self.confirmar = None;
            }
            Zona::Registros(i) => {
                if let Some(c) = lista.get(i) {
                    let titulo = match &c.proyecto {
                        Some(p) => format!("{} · {p}", c.nombre),
                        None => c.nombre.clone(),
                    };
                    if let Ok(mut d) = self.datos.lock() {
                        d.registros = None;
                    }
                    enviar(Accion::VerRegistros(Some((c.id.clone(), titulo))));
                    self.registros_abiertos = true;
                    self.registros_abajo = true;
                }
            }
            Zona::CerrarRegistros => {
                self.registros_abiertos = false;
                enviar(Accion::VerRegistros(None));
            }
            Zona::Copiar => {
                let texto = d.registros.as_ref().map(|r| r.lineas.join("\n")).unwrap_or_default();
                if sistema::copiar(&texto) {
                    self.copiado = Some(Instant::now());
                    unsafe { SetTimer(hwnd, RELOJ_EXPIRA, 1600, None) };
                }
            }
            // Borrar pide dos clics: el primero lo pone en rojo («¿Borrar?») durante unos segundos.
            Zona::BorrarImagen(i) | Zona::BorrarVolumen(i) | Zona::BorrarRed(i) => {
                if self.confirmar.is_some_and(|(c, t)| c == z && t.elapsed() < CONFIRMAR) {
                    self.confirmar = None;
                    let e = d.espacio.clone().unwrap_or_default();
                    match z {
                        Zona::BorrarImagen(_) => {
                            if let Some(img) = e.imagenes.get(i).filter(|x| !x.en_uso) {
                                enviar(Accion::BorrarImagen(img.id.clone()));
                            }
                        }
                        Zona::BorrarRed(_) => {
                            if let Some(r) = e.redes.get(i).filter(|r| !r.en_uso && !r.sistema) {
                                enviar(Accion::BorrarRed(r.id.clone()));
                            }
                        }
                        _ => {
                            if let Some(v) = e.volumenes.get(i).filter(|v| !v.en_uso && !config::protegido(&self.cfg, &v.nombre)) {
                                enviar(Accion::BorrarVolumen(v.nombre.clone()));
                            }
                        }
                    }
                } else {
                    self.confirmar = Some((z, Instant::now()));
                    unsafe { SetTimer(hwnd, RELOJ_EXPIRA, CONFIRMAR.as_millis() as u32 + 50, None) };
                }
            }
            Zona::Proteger(i) => {
                if let Some(v) = d.espacio.as_ref().and_then(|e| e.volumenes.get(i)) {
                    if let Some(pos) = self.cfg.protegidos.iter().position(|p| p == &v.nombre) {
                        self.cfg.protegidos.remove(pos);
                    } else if !config::protegido(&self.cfg, &v.nombre) {
                        self.cfg.protegidos.push(v.nombre.clone());
                    }
                    self.guardar_cfg();
                }
            }
            Zona::Ocultar => std::process::exit(10),
        }
        self.pintar(hwnd);
    }

    fn pintar(&mut self, hwnd: HWND) {
        let mut d = self.datos.lock().map(|d| d.clone()).unwrap_or_default();
        // VIGIA_DORMIDO: ver el modo de Docker apagado sin apagarlo.
        if std::env::var_os("VIGIA_DORMIDO").is_some() {
            d.docker = false;
        }
        // VIGIA_DEMO: Docker abierto con datos inventados (capturas del README sin depender del equipo).
        if std::env::var_os("VIGIA_DEMO").is_some() {
            let g = |x: f64| (x * sistema::GB) as u64;
            d.docker = true;
            d.trabajando = None;
            d.tarea = Some(true);
            (d.ram, d.ram_total, d.cpu) = (g(3.1), g(16.0), 14.0);
            (d.usado, d.cache, d.imagenes) = (Some(g(4.6)), Some(g(1.8)), Some(g(0.9)));
            d.vhdx = Some(g(8.4));
            // 15 proyectos pequeños con 3 contenedores cada uno (para probar el scroll).
            use crate::lenguajes::Lenguaje as L;
            let mut lista = vec![];
            let proyectos = ["tienda", "blog", "pagos", "chat", "agenda", "inventario", "notas", "fotos", "encuestas", "mapas", "foro", "cursos", "citas", "reportes", "correo"];
            let servicios = [("api", L::Python, vec![8000]), ("web", L::Node, vec![3000]), ("db", L::Postgres, vec![5432])];
            for (pi, pr) in proyectos.iter().enumerate() {
                for (si, (n, l, pu)) in servicios.iter().enumerate() {
                    let activo = !(pi == 0 && si == 0);
                    lista.push(datos::Contenedor {
                        id: format!("{pi:02}{si}"),
                        nombre: (*n).into(),
                        proyecto: Some((*pr).into()),
                        activo,
                        estado: if activo { "Activo" } else { "Detenido" },
                        puertos: if activo { pu.iter().map(|p| p + pi as u16).collect() } else { vec![] },
                        lenguaje: Some(*l),
                    });
                }
            }
            d.contenedores = Some(lista);
            let imagen = |n: &str, t: &str, uso: bool, l: Option<L>| datos::Imagen { id: n.into(), nombre: n.into(), tam: t.into(), en_uso: uso, lenguaje: l };
            let volumen = |n: &str, t: &str, uso: bool| datos::Volumen { nombre: n.into(), tam: t.into(), en_uso: uso };
            d.espacio = Some(datos::Espacio {
                imagenes: vec![
                    imagen("tienda-api:latest", "612MB", true, Some(L::Python)),
                    imagen("blog-web:latest", "488MB", true, Some(L::Node)),
                    imagen("postgres:16-alpine", "420MB", true, Some(L::Postgres)),
                    imagen("pagos-api:latest", "398MB", true, Some(L::Go)),
                    imagen("chat-web:latest", "341MB", false, Some(L::Node)),
                    imagen("redis:7-alpine", "61MB", true, Some(L::Redis)),
                    imagen("motor:latest", "38MB", false, Some(L::Rust)),
                    imagen("pedidos-api:latest", "301MB", true, Some(L::Java)),
                    imagen("facturas-api:latest", "212MB", true, Some(L::Dotnet)),
                    imagen("portal:latest", "180MB", true, Some(L::Php)),
                    imagen("panel-admin:latest", "160MB", true, Some(L::Ruby)),
                    imagen("mysql:8", "150MB", true, Some(L::Mysql)),
                    imagen("mongo:7", "140MB", true, Some(L::Mongo)),
                    imagen("nginx:alpine", "52MB", true, Some(L::Nginx)),
                    imagen("alpine:latest", "13MB", false, None),
                ],
                volumenes: vec![volumen("tienda_datos", "1.2GB", true), volumen("blog_datos", "310MB", true), volumen("cache_pruebas", "88MB", false)],
                redes: ["tienda_default", "blog_default", "pagos_default", "pruebas_vieja", "bridge", "host", "none"]
                    .iter()
                    .map(|n| datos::Red {
                        id: (*n).into(),
                        nombre: (*n).into(),
                        driver: if *n == "host" { "host".into() } else if *n == "none" { "null".into() } else { "bridge".into() },
                        en_uso: n.ends_with("_default") || *n == "bridge",
                        sistema: matches!(*n, "bridge" | "host" | "none"),
                    })
                    .collect(),
            });
            if std::env::var_os("VIGIA_CAIDA").is_some() {
                d.caidas = vec![datos::Caida { id: "a1ffff".into(), nombre: "api".into(), proyecto: Some("tienda".into()), codigo: "1".into(), oom: false }];
            }
        }
        // VIGIA_DISCO=GB: simula el tamaño del disco (para pruebas y capturas).
        if let Some(g) = std::env::var("VIGIA_DISCO").ok().and_then(|g| g.parse::<f64>().ok()) {
            d.vhdx = Some((g * sistema::GB) as u64);
        }
        if self.estado_leido.elapsed() > Duration::from_secs(3) {
            self.estado = config::leer("estado.json");
            self.estado_leido = Instant::now();
        }
        if std::env::var_os("VIGIA_DEMO").is_some() {
            let h = |a: f64, b: f64| config::Compactacion { cuando: self.estado.historial.first().map_or(0, |c| c.cuando), antes: (a * sistema::GB) as u64, despues: (b * sistema::GB) as u64 };
            self.estado.historial = vec![h(18.2, 7.9), h(14.6, 6.8), h(21.3, 8.1), h(12.4, 6.5), h(16.9, 7.2), h(9.8, 6.1)];
        }
        let tope = (self.cfg.tope_gb * sistema::GB) as u64;
        let pasado = (d.docker && d.vhdx.is_some_and(|v| v > tope)) || std::env::var_os("VIGIA_ROJO").is_some();
        // VIGIA_CUENTA: simula estar sobre el umbral (con VIGIA_VOLCAR la orden final solo se anota).
        let umbral = ((self.cfg.tope_gb + self.cfg.margen_gb) * sistema::GB) as u64;
        let sobre_umbral = (d.docker && d.vhdx.is_some_and(|v| v > umbral)) || std::env::var_os("VIGIA_CUENTA").is_some();
        // Al pasarse del tope avisa la pastilla (contorno rojo y mensaje); pasado el margen, la ventana.
        // Pasó tope + margen: cuenta atrás en una ventana aparte (se puede cancelar); el notch queda cerrado.
        if !sobre_umbral {
            self.reinicio_cancelado = false;
        }
        let puede = self.cfg.reinicio_auto && d.trabajando.is_none() && (d.tarea == Some(true) || std::env::var_os("VIGIA_CUENTA").is_some());
        if sobre_umbral && puede && !self.reinicio_cancelado && self.reinicio_en.is_none() {
            self.reinicio_en = Some(Instant::now() + ESPERA_REINICIO);
            self.abierto = false;
            unsafe { SetTimer(hwnd, RELOJ_CUENTA, 1000, None) };
        }
        if self.reinicio_en.is_some() && (!sobre_umbral || !self.cfg.reinicio_auto) {
            self.reinicio_en = None;
            unsafe { KillTimer(hwnd, RELOJ_CUENTA) };
        }
        if let Some(t) = self.reinicio_en
            && Instant::now() >= t
        {
            self.reinicio_en = None;
            unsafe { KillTimer(hwnd, RELOJ_CUENTA) };
            self.reiniciar_y_compactar();
        }

        // La lista de contenedores solo se pide mientras se ve.
        let ver = self.abierto && d.docker && self.pestana == Pestana::Contenedores;
        if ver && !self.ver_contenedores.swap(true, Ordering::Relaxed) {
            let _ = self.tx.send(Accion::Refrescar);
        }
        if !ver {
            self.ver_contenedores.store(false, Ordering::Relaxed);
        }
        let ver = self.abierto && d.docker && self.pestana == Pestana::Espacio;
        if ver && !self.ver_espacio.swap(true, Ordering::Relaxed) {
            let _ = self.tx.send(Accion::Refrescar);
        }
        if !ver {
            self.ver_espacio.store(false, Ordering::Relaxed);
        }
        if self.confirmar.is_some_and(|(_, t)| t.elapsed() >= CONFIRMAR) {
            self.confirmar = None;
        }
        if self.copiado.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
            self.copiado = None;
        }
        // Sin Docker no hay registros que mirar.
        if self.registros_abiertos && !d.docker {
            self.registros_abiertos = false;
            let _ = self.tx.send(Accion::VerRegistros(None));
        }

        let vista = Vista {
            d: &d,
            cfg: &self.cfg,
            estado: &self.estado,
            pasado,
            expandidos: &self.expandidos,
            sub_notch: self.sub_notch,
            confirmar: self.confirmar.map(|(z, _)| z),
            inicios: &self.inicios,
            seccion: self.seccion,
        };
        // Pastilla: con Docker apagado, o con Docker abierto en modo compacto.
        let pastilla = !d.docker || (self.compacto && !self.abierto);
        let ancho_pastilla = {
            let mut p = Pintor { lienzo: None, mascara: None, fuentes: &mut self.fuentes, escala: 1.0, alfa: 1.0 };
            dormido::ancho(&mut p, &vista)
        };
        let (cerrada, ancho_abierta, inicio_cuerpo) = if !d.docker {
            ((ancho_pastilla, dormido::ALTO), ANCHO_DORMIDA_ABIERTA, dormido::ALTO + 8.0)
        } else if pastilla {
            ((ancho_pastilla, dormido::ALTO), ANCHO_ABIERTA, CUERPO)
        } else {
            ((ANCHO_FILA + 28.0, ALTO_FILA), ANCHO_ABIERTA, CUERPO)
        };
        let ancho_contenido = ancho_abierta - 2.0 * MARGEN;

        // Alto del contenido: se mide dibujando sin lienzo. Si no cabe en la pantalla, se desplaza con la rueda.
        let contenido = {
            let mut p = Pintor { lienzo: None, mascara: None, fuentes: &mut self.fuentes, escala: 1.0, alfa: 1.0 };
            let mut t = Toque { zonas: &mut vec![], encima: None };
            cuerpo(&mut p, &mut t, &vista, self.pestana, 0.0, ancho_contenido, inicio_cuerpo) + 16.0
        };
        let maximo = (self.pantalla.1 as f32 / self.escala * 0.8).max(300.0);
        let alto_abierta = contenido.min(maximo);
        self.desplazamiento = self.desplazamiento.clamp(0.0, (contenido - alto_abierta).max(0.0));

        // Animación suave (ease-out exponencial, independiente de los cuadros por segundo).
        let (meta_w, meta_h, meta_a) = if self.abierto { (ancho_abierta, alto_abierta, 1.0) } else { (cerrada.0, cerrada.1, 0.0) };
        let dt = self.tick.elapsed().as_secs_f32().min(0.05);
        self.tick = Instant::now();
        let lejos = (meta_w - self.ancho).abs() > 0.4 || (meta_h - self.alto).abs() > 0.4 || (meta_a - self.apertura).abs() > 0.01;
        if lejos && !self.animando {
            self.animando = true;
            unsafe { SetTimer(hwnd, RELOJ, 15, None) };
        } else if lejos {
            let k = 1.0 - (-dt / 0.065).exp();
            self.ancho += (meta_w - self.ancho) * k;
            self.alto += (meta_h - self.alto) * k;
            self.apertura += (meta_a - self.apertura) * k;
        } else {
            (self.ancho, self.alto, self.apertura) = (meta_w, meta_h, meta_a);
            if self.animando {
                self.animando = false;
                unsafe { KillTimer(hwnd, RELOJ) };
            }
        }

        let e = self.escala;
        let pw = ((self.ancho + 2.0 * FILETE) * e).ceil() as u32;
        let ph = (self.alto * e).ceil() as u32 + 1;
        let (Some(mut lienzo), Some(mut mascara)) = (Pixmap::new(pw, ph), Mask::new(pw, ph)) else { return };
        let radio = if self.alto < ALTO_FILA - 4.0 { 16.0 } else { 24.0 };
        let forma = notch(FILETE, self.ancho, self.alto, radio);
        let mut negro = Paint::default();
        negro.anti_alias = true;
        negro.set_color_rgba8(NEGRO[0], NEGRO[1], NEGRO[2], NEGRO[3]);
        lienzo.fill_path(&forma, &negro, FillRule::Winding, Transform::from_scale(e, e), None);
        mascara.fill_path(&forma, FillRule::Winding, true, Transform::from_scale(e, e));
        if pasado {
            // Crítico: contorno rojo por el borde del notch (la máscara deja solo la mitad de adentro).
            let mut rojo = Paint::default();
            rojo.anti_alias = true;
            rojo.set_color_rgba8(ROJO[0], ROJO[1], ROJO[2], 255);
            let borde = borde_notch(FILETE, self.ancho, self.alto, radio);
            let trazo = Stroke { width: 4.0, ..Default::default() };
            lienzo.stroke_path(&borde, &rojo, &trazo, Transform::from_scale(e, e), Some(&mascara));
        }

        let x0 = FILETE;
        let mut zonas: Zonas = vec![(Caja { x: x0, y: 0.0, w: self.ancho, h: cerrada.1 }, Zona::Fila)];
        {
            let mut p = Pintor { lienzo: Some(&mut lienzo), mascara: Some(&mascara), fuentes: &mut self.fuentes, escala: e, alfa: 1.0 };
            // El contenido aparece cuando ya está casi abierta.
            let alfa = ((self.apertura - 0.4) / 0.6).clamp(0.0, 1.0);
            if alfa > 0.0 {
                p.alfa = alfa * alfa;
                let x = x0 + (self.ancho - ancho_contenido) / 2.0;
                let mut zc = vec![];
                cuerpo(&mut p, &mut Toque { zonas: &mut zc, encima: self.encima }, &vista, self.pestana, x, ancho_contenido, inicio_cuerpo - self.desplazamiento);
                // Lo que se desplaza pasa por debajo de la cabecera.
                p.alfa = 1.0;
                p.rect(0.0, 0.0, self.ancho + 2.0 * FILETE, inicio_cuerpo - 4.0, 0.0, NEGRO);
                p.alfa = alfa * alfa;
                let mut zs = vec![];
                if d.docker {
                    segmentos(&mut p, &mut Toque { zonas: &mut zs, encima: self.encima }, self.pestana, x, ancho_contenido, ALTO_FILA + 2.0);
                }
                if alfa > 0.9 {
                    let (arriba, abajo) = (inicio_cuerpo - 4.0, self.alto);
                    zonas.extend(zc.into_iter().filter(|(c, _)| c.y >= arriba && c.y + c.h <= abajo));
                    zonas.extend(zs);
                }
            }
            p.alfa = 1.0;
            if pastilla {
                dormido::fila(&mut p, &vista, x0 + self.ancho / 2.0);
            } else {
                vistas::fila(&mut p, &vista, x0 + (self.ancho - ANCHO_FILA) / 2.0, self.encima == Some(Zona::Fila) || self.abierto);
            }
        }
        self.zonas = zonas;
        // VIGIA_VOLCAR=carpeta: guarda cada cuadro (RGBA crudo) para revisarlo sin capturar la pantalla.
        if let Some(c) = std::env::var_os("VIGIA_VOLCAR") {
            let n = format!("{}x{}.rgba", lienzo.width(), lienzo.height());
            let _ = std::fs::write(std::path::Path::new(&c).join(n), lienzo.data());
        }
        let x = (self.pantalla.0 - lienzo.width() as i32) / 2;
        presentar(hwnd, &lienzo, (x, 0));
        if self.reinicio_en.is_some() {
            self.pintar_dialogo();
        } else {
            self.cerrar_dialogo();
        }
        if self.registros_abiertos {
            self.pintar_registros();
        } else {
            self.cerrar_registros();
        }
    }

    /// Abre (si hace falta) y dibuja la ventana de registros en el centro de la pantalla.
    fn pintar_registros(&mut self) {
        use vistas::registros as r;
        if self.registros == 0 {
            unsafe {
                let clase: Vec<u16> = "VigiaDockerRegistros\0".encode_utf16().collect();
                let titulo: Vec<u16> = "Registros · Vigía Docker\0".encode_utf16().collect();
                let h = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    clase.as_ptr(),
                    titulo.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                self.registros = h as isize;
            }
        }
        let registros = self.datos.lock().ok().and_then(|d| d.registros.clone());
        let renglones = {
            let p = Pintor { lienzo: None, mascara: None, fuentes: &mut self.fuentes, escala: 1.0, alfa: 1.0 };
            registros.as_ref().map(|x| r::renglones(&p, x)).unwrap_or_default()
        };
        let maximo = (r::alto_contenido(renglones.len()) - r::alto_cuerpo()).max(0.0);
        if self.registros_abajo {
            self.registros_desplazamiento = maximo;
        }
        self.registros_desplazamiento = self.registros_desplazamiento.clamp(0.0, maximo);
        if self.registros_desplazamiento >= maximo - 0.5 {
            self.registros_abajo = true;
        }
        let e = self.escala;
        let (w, h) = (r::ANCHO + 2.0 * r::SOMBRA, r::ALTO + 2.0 * r::SOMBRA);
        let (pw, ph) = ((w * e).ceil() as u32, (h * e).ceil() as u32);
        let Some(mut lienzo) = Pixmap::new(pw, ph) else { return };
        let mut zonas = vec![];
        {
            let mut p = Pintor { lienzo: Some(&mut lienzo), mascara: None, fuentes: &mut self.fuentes, escala: e, alfa: 1.0 };
            let mut t = Toque { zonas: &mut zonas, encima: self.registros_encima };
            r::dibujar(&mut p, &mut t, registros.as_ref(), &renglones, self.registros_desplazamiento, self.copiado.is_some());
        }
        self.registros_zonas = zonas;
        if let Some(c) = std::env::var_os("VIGIA_VOLCAR") {
            let _ = std::fs::write(std::path::Path::new(&c).join(format!("registros-{pw}x{ph}.rgba")), lienzo.data());
        }
        let pos = ((self.pantalla.0 - pw as i32) / 2, (self.pantalla.1 - ph as i32) / 3);
        let hwnd = self.registros as HWND;
        presentar(hwnd, &lienzo, pos);
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn cerrar_registros(&mut self) {
        if self.registros != 0 {
            let h = std::mem::take(&mut self.registros) as HWND;
            self.registros_zonas.clear();
            self.registros_encima = None;
            self.registros_siguiendo = false;
            unsafe { DestroyWindow(h) };
        }
    }

    /// Abre (si hace falta) y dibuja la ventana de aviso en el centro de la pantalla.
    fn pintar_dialogo(&mut self) {
        let Some(fin) = self.reinicio_en else { return };
        if self.dialogo == 0 {
            unsafe {
                let clase: Vec<u16> = "VigiaDockerDialogo\0".encode_utf16().collect();
                let titulo: Vec<u16> = "Vigía Docker\0".encode_utf16().collect();
                let h = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    clase.as_ptr(),
                    titulo.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                self.dialogo = h as isize;
            }
        }
        let e = self.escala;
        let (w, h) = (dialogo::ANCHO + 2.0 * dialogo::SOMBRA, dialogo::ALTO + 2.0 * dialogo::SOMBRA);
        let (pw, ph) = ((w * e).ceil() as u32, (h * e).ceil() as u32);
        let Some(mut lienzo) = Pixmap::new(pw, ph) else { return };
        let aviso = dialogo::Aviso {
            segundos: fin.saturating_duration_since(Instant::now()).as_secs() + 1,
            total: ESPERA_REINICIO.as_secs(),
            tope_gb: self.cfg.tope_gb,
            margen_gb: self.cfg.margen_gb,
            icono: &self.icono,
        };
        let mut zonas = vec![];
        {
            let mut p = Pintor { lienzo: Some(&mut lienzo), mascara: None, fuentes: &mut self.fuentes, escala: e, alfa: 1.0 };
            dialogo::dibujar(&mut p, &mut Toque { zonas: &mut zonas, encima: self.dialogo_encima }, &aviso);
        }
        self.dialogo_zonas = zonas;
        let pos = ((self.pantalla.0 - pw as i32) / 2, (self.pantalla.1 - ph as i32) * 2 / 5);
        if let Some(c) = std::env::var_os("VIGIA_VOLCAR") {
            let _ = std::fs::write(std::path::Path::new(&c).join(format!("dialogo-{pw}x{ph}.rgba")), lienzo.data());
        }
        let hwnd = self.dialogo as HWND;
        presentar(hwnd, &lienzo, pos);
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn cerrar_dialogo(&mut self) {
        if self.dialogo != 0 {
            let h = std::mem::take(&mut self.dialogo) as HWND;
            self.dialogo_zonas.clear();
            self.dialogo_encima = None;
            self.dialogo_siguiendo = false;
            unsafe { DestroyWindow(h) };
        }
    }

    fn reiniciar_y_compactar(&mut self) {
        // Ya lanzado: no vuelve a contar hasta que el disco baje del umbral.
        self.reinicio_cancelado = true;
        // En pruebas solo se anota: no se cierra Docker.
        if let Some(c) = std::env::var_os("VIGIA_VOLCAR") {
            let _ = std::fs::write(std::path::Path::new(&c).join("orden.txt"), "ReiniciarYCompactar");
            return;
        }
        let _ = self.tx.send(Accion::ReiniciarYCompactar);
    }

    fn tocar_dialogo(&mut self, z: Zona) {
        let notch = VENTANA.load(Ordering::SeqCst) as HWND;
        self.tocar(z, notch);
    }
}

/// Mensajes de la ventana de aviso: ratón y teclado (Esc cancela, Enter compacta).
unsafe extern "system" fn procedimiento_dialogo(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let punto = |lp: LPARAM| ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32);
    let zona = |a: &App, x: f32, y: f32| a.dialogo_zonas.iter().rev().find(|(c, _)| c.tiene(x / a.escala, y / a.escala)).map(|(_, z)| *z);
    let hecho = match msg {
        WM_MOUSEMOVE => con_app(|a| {
            if !a.dialogo_siguiendo {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                unsafe { TrackMouseEvent(&mut t) };
                a.dialogo_siguiendo = true;
            }
            let (x, y) = punto(lp);
            let z = zona(a, x, y);
            if z != a.dialogo_encima {
                a.dialogo_encima = z;
                a.pintar_dialogo();
            }
        }),
        0x02A3 /* WM_MOUSELEAVE */ => con_app(|a| {
            a.dialogo_siguiendo = false;
            if a.dialogo_encima.take().is_some() {
                a.pintar_dialogo();
            }
        }),
        WM_SETCURSOR => {
            if con_app(|a| a.dialogo_encima.is_some()).unwrap_or(false) {
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                return 1;
            }
            None
        }
        WM_LBUTTONUP => con_app(|a| {
            let (x, y) = punto(lp);
            if let Some(z) = zona(a, x, y) {
                a.tocar_dialogo(z);
            }
        }),
        WM_KEYDOWN => match wp as u16 {
            0x1B => con_app(|a| a.tocar_dialogo(Zona::Cancelar)),
            0x0D => con_app(|a| a.tocar_dialogo(Zona::CompactarYa)),
            _ => None,
        },
        _ => None,
    };
    if hecho.is_some() { 0 } else { unsafe { DefWindowProcW(hwnd, msg, wp, lp) } }
}

/// Pasa el lienzo a la ventana con su transparencia, con la esquina en `(px, py)` de la pantalla.
fn presentar(hwnd: HWND, lienzo: &Pixmap, (px, py): (i32, i32)) {
    let (w, h) = (lienzo.width() as i32, lienzo.height() as i32);
    unsafe {
        let pantalla = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(pantalla);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            // tiny-skia: RGBA premultiplicado → Windows: BGRA premultiplicado.
            let destino = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (o, i) in destino.chunks_exact_mut(4).zip(lienzo.data().chunks_exact(4)) {
                o[0] = i[2];
                o[1] = i[1];
                o[2] = i[0];
                o[3] = i[3];
            }
            let viejo = SelectObject(mem, bmp);
            let pos = POINT { x: px, y: py };
            let tam = SIZE { cx: w, cy: h };
            let origen = POINT { x: 0, y: 0 };
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, pantalla, &pos, &tam, mem, &origen, 0, &mezcla, ULW_ALPHA);
            SelectObject(mem, viejo);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), pantalla);
    }
}

/// Abre una dirección en el navegador predeterminado.
fn abrir(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let ancho = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (verbo, dir) = (ancho("open"), ancho(url));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verbo.as_ptr(), dir.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// Mensajes de la ventana de registros: ratón, rueda y Esc para cerrarla.
unsafe extern "system" fn procedimiento_registros(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let punto = |lp: LPARAM| ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32);
    let zona = |a: &App, x: f32, y: f32| a.registros_zonas.iter().rev().find(|(c, _)| c.tiene(x / a.escala, y / a.escala)).map(|(_, z)| *z);
    let notch = || VENTANA.load(Ordering::SeqCst) as HWND;
    let hecho = match msg {
        WM_MOUSEMOVE => con_app(|a| {
            if !a.registros_siguiendo {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                unsafe { TrackMouseEvent(&mut t) };
                a.registros_siguiendo = true;
            }
            let (x, y) = punto(lp);
            let z = zona(a, x, y);
            if z != a.registros_encima {
                a.registros_encima = z;
                a.pintar_registros();
            }
        }),
        0x02A3 /* WM_MOUSELEAVE */ => con_app(|a| {
            a.registros_siguiendo = false;
            if a.registros_encima.take().is_some() {
                a.pintar_registros();
            }
        }),
        WM_MOUSEWHEEL => con_app(|a| {
            let pasos = ((wp >> 16) & 0xffff) as i16 as f32 / 120.0;
            a.registros_desplazamiento -= pasos * 17.0 * 3.0;
            if pasos > 0.0 {
                a.registros_abajo = false;
            }
            a.pintar_registros();
        }),
        WM_SETCURSOR => {
            if con_app(|a| a.registros_encima.is_some()).unwrap_or(false) {
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                return 1;
            }
            None
        }
        WM_LBUTTONUP => con_app(|a| {
            let (x, y) = punto(lp);
            if let Some(z) = zona(a, x, y) {
                a.tocar(z, notch());
            }
        }),
        WM_KEYDOWN if wp as u16 == 0x1B => con_app(|a| a.tocar(Zona::CerrarRegistros, notch())),
        _ => None,
    };
    if hecho.is_some() { 0 } else { unsafe { DefWindowProcW(hwnd, msg, wp, lp) } }
}
