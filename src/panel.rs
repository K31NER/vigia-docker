//! El notch: ventana nativa de Windows con transparencia por píxel (UpdateLayeredWindow), arriba en el centro.
//! Cerrado muestra disco, RAM y CPU; al tocarlo se despliega hacia abajo con los detalles y ajustes.
//! Solo se redibuja cuando cambia algo (datos, ratón o animación).

use crate::config::{self, Config, Estado};
use crate::dibujo::{Fuentes, NEGRITA, NORMAL, Pintor, Rgba, notch};
use crate::sistema::{self, BASE, gb};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_skia::{FillRule, Mask, Paint, Pixmap, Transform};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const FILETE: f32 = 14.0;
const ALTO: f32 = 46.0;
const ANILLO: f32 = 30.0;
const ITEM: f32 = 76.0;
const FILA: f32 = 3.0 * ITEM + 36.0;
const ANCHO_CERRADA: f32 = FILA + 28.0;
const ANCHO_ABIERTA: f32 = 340.0;
const MARGEN: f32 = 20.0;

const NEGRO: Rgba = [10, 10, 11, 255];
const BLANCO: Rgba = [255, 255, 255, 255];
const PISTA: Rgba = [58, 58, 60, 255];
const NARANJA: Rgba = [255, 106, 44, 255];
const VERDE: Rgba = [48, 209, 88, 255];
const AMARILLO: Rgba = [255, 214, 10, 255];
const ROJO: Rgba = [255, 69, 58, 255];
const GRIS: Rgba = [152, 152, 157, 255];
const APAGADO: Rgba = [90, 90, 94, 255];
const BOTON: Rgba = [28, 28, 30, 255];
const BOTON_ENCIMA: Rgba = [48, 48, 51, 255];
const SEPARADOR: Rgba = [44, 44, 46, 255];

// Material Icons (Google), variante redondeada.
const I_DISCO: u32 = 0xe1db;
const I_RAM: u32 = 0xe30d;
const I_CPU: u32 = 0xe322;
const I_AJUSTES: u32 = 0xe8b8;
const I_OCULTAR: u32 = 0xe8f5;
const I_CERRAR: u32 = 0xe5cd;
const I_CACHE: u32 = 0xf0ff;
const I_IMAGENES: u32 = 0xe16c;
const I_COMPACTAR: u32 = 0xe94d;
const I_AVISO: u32 = 0xe002;
const I_PERMISO: u32 = 0xe8ac;

const WM_DATOS: u32 = WM_APP + 1;
const RELOJ: usize = 1;
static VENTANA: AtomicIsize = AtomicIsize::new(0);

pub enum Accion {
    LimpiarCache,
    LimpiarImagenes,
    CerrarYCompactar,
    Permiso,
}

#[derive(Default, Clone)]
struct Datos {
    vhdx: Option<u64>,
    usado: Option<u64>,
    ram: u64,
    ram_total: u64,
    cpu: f32,
    cache: Option<u64>,
    imagenes: Option<u64>,
    /// None mientras no se ha comprobado (no se muestra «Dar permiso» por un instante).
    tarea: Option<bool>,
    trabajando: Option<&'static str>,
    cerrar: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Zona {
    Fila,
    Cerrar,
    Menos,
    Mas,
    Auto,
    Permiso,
    Cache,
    Imagenes,
    Compactar,
    Ocultar,
}

#[derive(Clone, Copy)]
struct Caja {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Caja {
    fn tiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

/// Lo que la tarjeta necesita para dibujarse.
struct Vista<'a> {
    d: &'a Datos,
    cfg: &'a Config,
    estado: &'a Estado,
    pasado: bool,
}

struct App {
    datos: Arc<Mutex<Datos>>,
    tx: Sender<Accion>,
    cfg: Config,
    estado: Estado,
    estado_leido: Instant,
    fuentes: Fuentes,
    escala: f32,
    pantalla_w: i32,
    abierto: bool,
    ancho: f32,
    alto: f32,
    tick: Instant,
    animando: bool,
    encima: Option<Zona>,
    zonas: Vec<(Caja, Zona)>,
    siguiendo: bool,
    tope_avisado: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn correr() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let datos = Arc::new(Mutex::new(Datos::default()));
    let (tx, rx) = channel();
    let d = datos.clone();
    std::thread::spawn(move || trabajador(d, rx));

    let abierto = std::env::var_os("VIGIA_ABIERTO").is_some();
    let app = App {
        datos,
        tx,
        cfg: config::leer("config.json"),
        estado: config::leer("estado.json"),
        estado_leido: Instant::now(),
        fuentes: Fuentes::cargar(),
        escala: 1.0,
        pantalla_w: 1920,
        abierto,
        ancho: ANCHO_CERRADA,
        alto: ALTO,
        tick: Instant::now(),
        animando: false,
        encima: None,
        zonas: vec![],
        siguiendo: false,
        tope_avisado: false,
    };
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
    let (w, dpi) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetDpiForSystem()) };
    con_app(|a| {
        a.pantalla_w = w;
        a.escala = dpi as f32 / 96.0;
    });
}

unsafe extern "system" fn procedimiento(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let punto = |lp: LPARAM| ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32);
    match msg {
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
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut t) };
                    a.siguiendo = true;
                }
                let z = a.zona(x / a.escala, y / a.escala);
                if z != a.encima {
                    a.encima = z;
                    a.pintar(hwnd);
                }
            });
            0
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            con_app(|a| {
                a.siguiendo = false;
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

impl App {
    fn zona(&self, x: f32, y: f32) -> Option<Zona> {
        // Las de la tarjeta van después: tienen prioridad sobre la fila.
        self.zonas.iter().rev().find(|(c, _)| c.tiene(x, y)).map(|(_, z)| *z)
    }

    fn guardar_cfg(&self) {
        config::guardar("config.json", &self.cfg);
    }

    fn tocar(&mut self, z: Zona, hwnd: HWND) {
        let enviar = |a: Accion| {
            let _ = self.tx.send(a);
        };
        match z {
            Zona::Fila => self.abierto = !self.abierto,
            Zona::Cerrar => self.abierto = false,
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
            Zona::Ocultar => std::process::exit(10),
        }
        self.pintar(hwnd);
    }

    fn pintar(&mut self, hwnd: HWND) {
        let d = self.datos.lock().map(|d| d.clone()).unwrap_or_default();
        if d.cerrar {
            unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
            return;
        }
        if self.estado_leido.elapsed() > Duration::from_secs(5) {
            self.estado = config::leer("estado.json");
            self.estado_leido = Instant::now();
        }
        let tope = (self.cfg.tope_gb * sistema::GB) as u64;
        let pasado = d.vhdx.is_some_and(|v| v > tope);
        // Al pasarse del tope se abre sola una vez para avisar.
        if pasado && !self.tope_avisado {
            self.tope_avisado = true;
            self.abierto = true;
        }

        // Altura de la tarjeta: se mide dibujando sin lienzo.
        let vista = Vista { d: &d, cfg: &self.cfg, estado: &self.estado, pasado };
        let ancho_contenido = ANCHO_ABIERTA - 2.0 * MARGEN;
        let alto_abierta = {
            let mut p = Pintor { lienzo: None, mascara: None, fuentes: &mut self.fuentes, escala: 1.0, alfa: 1.0 };
            tarjeta(&mut p, &vista, &mut vec![], None, 0.0, ancho_contenido, ALTO + 2.0) + 16.0
        };

        // Animación suave (ease-out exponencial, independiente de los cuadros por segundo).
        let (meta_w, meta_h) = if self.abierto { (ANCHO_ABIERTA, alto_abierta) } else { (ANCHO_CERRADA, ALTO) };
        let dt = self.tick.elapsed().as_secs_f32().min(0.05);
        self.tick = Instant::now();
        let k = if self.animando { 1.0 - (-dt / 0.065).exp() } else { 0.0 };
        let lejos = (meta_w - self.ancho).abs() > 0.4 || (meta_h - self.alto).abs() > 0.4;
        if lejos && !self.animando {
            // Arranca la animación: el primer paso lo da el reloj.
            self.animando = true;
            unsafe { SetTimer(hwnd, RELOJ, 15, None) };
        } else if lejos {
            self.ancho += (meta_w - self.ancho) * k;
            self.alto += (meta_h - self.alto) * k;
        } else {
            self.ancho = meta_w;
            self.alto = meta_h;
            if self.animando {
                self.animando = false;
                unsafe { KillTimer(hwnd, RELOJ) };
            }
        }

        let e = self.escala;
        let ancho_ventana = self.ancho + 2.0 * FILETE;
        let pw = (ancho_ventana * e).ceil() as u32;
        let ph = (self.alto * e).ceil() as u32 + 1;
        let (Some(mut lienzo), Some(mut mascara)) = (Pixmap::new(pw, ph), Mask::new(pw, ph)) else { return };
        let forma = notch(FILETE, self.ancho, self.alto, 24.0);
        let mut negro = Paint::default();
        negro.anti_alias = true;
        negro.set_color_rgba8(NEGRO[0], NEGRO[1], NEGRO[2], NEGRO[3]);
        lienzo.fill_path(&forma, &negro, FillRule::Winding, Transform::from_scale(e, e), None);
        mascara.fill_path(&forma, FillRule::Winding, true, Transform::from_scale(e, e));

        let x0 = FILETE;
        let mut zonas = vec![(Caja { x: x0, y: 0.0, w: self.ancho, h: ALTO }, Zona::Fila)];
        {
            let mut p = Pintor { lienzo: Some(&mut lienzo), mascara: Some(&mascara), fuentes: &mut self.fuentes, escala: e, alfa: 1.0 };
            fila(&mut p, &d, &self.cfg, pasado, x0 + (self.ancho - FILA) / 2.0, self.encima == Some(Zona::Fila) || self.abierto);
            // El contenido aparece cuando la tarjeta ya está casi abierta.
            let apertura = ((self.ancho - ANCHO_CERRADA) / (ANCHO_ABIERTA - ANCHO_CERRADA)).clamp(0.0, 1.0);
            let alfa = ((apertura - 0.45) / 0.55).clamp(0.0, 1.0);
            if alfa > 0.0 {
                p.alfa = alfa * alfa;
                let x = x0 + (self.ancho - ancho_contenido) / 2.0;
                let mut zt = vec![];
                tarjeta(&mut p, &vista, &mut zt, self.encima, x, ancho_contenido, ALTO + 2.0);
                if alfa > 0.9 {
                    zonas.extend(zt);
                }
            }
        }
        self.zonas = zonas;
        // VIGIA_VOLCAR=carpeta: guarda cada cuadro (RGBA crudo) para revisarlo sin capturar la pantalla.
        if let Some(c) = std::env::var_os("VIGIA_VOLCAR") {
            let n = format!("{}x{}.rgba", lienzo.width(), lienzo.height());
            let _ = std::fs::write(std::path::Path::new(&c).join(n), lienzo.data());
        }
        presentar(hwnd, &lienzo, self.pantalla_w);
    }
}

/// La fila de arriba: tres anillos con su porcentaje y el engrane.
fn fila(p: &mut Pintor, d: &Datos, cfg: &Config, pasado: bool, inicio: f32, engrane_activo: bool) {
    let tope = cfg.tope_gb * sistema::GB;
    let frac_disco = d.vhdx.map(|v| (v as f64 / tope) as f32);
    let frac_ram = (d.ram_total > 0).then(|| d.ram as f32 / d.ram_total as f32);
    let indicadores = [
        (I_DISCO, frac_disco, if pasado { ROJO } else { NARANJA }),
        (I_RAM, frac_ram, VERDE),
        (I_CPU, Some(d.cpu / 100.0), AMARILLO),
    ];
    let medio = ALTO / 2.0;
    for (i, (icono, frac, color)) in indicadores.into_iter().enumerate() {
        let cx = inicio + i as f32 * ITEM + ANILLO / 2.0;
        p.anillo(cx, medio, ANILLO / 2.0 - 1.5, 3.0, frac.unwrap_or(0.0), PISTA, color);
        p.icono(icono, cx, medio, 16.0, BLANCO);
        let texto = frac.map_or("—".to_string(), |f| format!("{:.0}%", f * 100.0));
        p.texto(&texto, cx + ANILLO / 2.0 + 7.0, medio, 14.0, NORMAL, if color == ROJO { ROJO } else { BLANCO }, 0.0);
    }
    p.icono(I_AJUSTES, inicio + FILA - 14.0, medio, 22.0, if engrane_activo { BLANCO } else { GRIS });
}

/// La tarjeta desplegada. Devuelve dónde termina (para medir su altura).
fn tarjeta(p: &mut Pintor, v: &Vista, z: &mut Vec<(Caja, Zona)>, enc: Option<Zona>, x: f32, w: f32, mut y: f32) -> f32 {
    let der = x + w;
    let d = v.d;

    let tw = p.texto("Docker", x, y + 16.0, 17.0, NEGRITA, BLANCO, 0.0);
    p.circulo(x + tw + 10.0, y + 17.0, 4.0, VERDE);
    boton_icono(p, z, enc, Zona::Cerrar, I_CERRAR, der - 12.0, y + 16.0);
    y += 40.0;

    if v.pasado {
        let t = format!("Pasaste el tope de {:.0} GB. Borra caché o imágenes para seguir trabajando.", v.cfg.tope_gb);
        y = aviso(p, x, w, y, ROJO, &t) + 10.0;
    }
    if let Some(a) = &v.estado.aviso {
        y = aviso(p, x, w, y, AMARILLO, a) + 10.0;
    }

    let disco = d.vhdx.map_or("—".into(), |b| format!("{} de {:.0} GB", gb(b), v.cfg.tope_gb));
    fila_dato(p, x, der, y, I_DISCO, "Disco", &disco, if v.pasado { ROJO } else { NARANJA });
    y += 28.0;
    let detalle = match (d.usado, d.vhdx) {
        (Some(u), Some(b)) => format!("Dentro hay {} · al cerrar se recuperan {}", gb(u), gb(b.saturating_sub(u + BASE))),
        _ => "Midiendo lo que hay dentro…".into(),
    };
    p.texto(&detalle, x, y + 7.0, 12.0, NORMAL, GRIS, 0.0);
    y += 24.0;
    fila_dato(p, x, der, y, I_RAM, "RAM", &format!("{} de {}", gb(d.ram), gb(d.ram_total)), VERDE);
    y += 32.0;
    fila_dato(p, x, der, y, I_CPU, "CPU", &format!("{:.0} %", d.cpu), AMARILLO);
    y += 30.0;

    p.linea(x, y + 6.0, der, y + 6.0, 1.0, SEPARADOR);
    y += 16.0;

    p.texto("Tope del disco", x, y + 14.0, 14.0, NORMAL, BLANCO, 0.0);
    mini_boton(p, z, enc, Zona::Mas, "+", der - 30.0, y + 2.0);
    p.texto(&format!("{:.0} GB", v.cfg.tope_gb), der - 38.0, y + 14.0, 14.0, NEGRITA, BLANCO, 1.0);
    mini_boton(p, z, enc, Zona::Menos, "−", der - 38.0 - 52.0 - 30.0, y + 2.0);
    y += 38.0;

    p.texto("Compactar al cerrar Docker", x, y + 12.0, 14.0, NORMAL, BLANCO, 0.0);
    let (sx, sy) = (der - 40.0, y);
    p.rect(sx, sy, 40.0, 24.0, 12.0, if v.cfg.compactar_auto { VERDE } else { PISTA });
    p.circulo(if v.cfg.compactar_auto { sx + 28.0 } else { sx + 12.0 }, sy + 12.0, 10.0, BLANCO);
    z.push((Caja { x: sx, y: sy, w: 40.0, h: 24.0 }, Zona::Auto));
    y += 34.0;

    if d.tarea == Some(false) {
        for l in p.fuentes.envolver(NORMAL, 12.0, "Para compactar solo hace falta dar permiso de administrador una vez.", w) {
            p.texto(&l, x, y + 7.0, 12.0, NORMAL, GRIS, 0.0);
            y += 17.0;
        }
        y += 6.0;
        y = boton(p, z, enc, Zona::Permiso, I_PERMISO, "Dar permiso", true, x, w, y);
    }

    p.linea(x, y + 6.0, der, y + 6.0, 1.0, SEPARADOR);
    y += 18.0;

    let libre = d.trabajando.is_none();
    let (cache, imagenes) = (d.cache.unwrap_or(0), d.imagenes.unwrap_or(0));
    y = boton(p, z, enc, Zona::Cache, I_CACHE, &format!("Borrar caché de compilación · {}", gb(cache)), libre && cache > 0, x, w, y);
    y = boton(p, z, enc, Zona::Imagenes, I_IMAGENES, &format!("Borrar imágenes sin uso · {}", gb(imagenes)), libre && imagenes > 0, x, w, y);
    y = boton(p, z, enc, Zona::Compactar, I_COMPACTAR, "Cerrar Docker y compactar", libre && d.tarea != Some(false), x, w, y);

    if let Some(t) = d.trabajando {
        p.texto(&format!("{t}…"), x, y + 6.0, 12.0, NORMAL, AMARILLO, 0.0);
        y += 20.0;
    }
    if let Some(u) = &v.estado.ultima {
        let t = format!("Última compactación {}: {} → {}", sistema::hace(u.cuando), gb(u.antes), gb(u.despues));
        p.texto(&t, x, y + 6.0, 12.0, NORMAL, GRIS, 0.0);
        y += 22.0;
    }
    boton(p, z, enc, Zona::Ocultar, I_OCULTAR, "Ocultar hasta abrir Docker de nuevo", true, x, w, y)
}

fn fila_dato(p: &mut Pintor, x: f32, der: f32, y: f32, icono: u32, titulo: &str, valor: &str, color: Rgba) {
    p.icono(icono, x + 10.0, y + 11.0, 20.0, color);
    p.texto(titulo, x + 30.0, y + 11.0, 14.0, NORMAL, GRIS, 0.0);
    p.texto(valor, der, y + 11.0, 14.0, NEGRITA, BLANCO, 1.0);
}

fn aviso(p: &mut Pintor, x: f32, w: f32, y: f32, color: Rgba, texto: &str) -> f32 {
    let lineas = p.fuentes.envolver(NORMAL, 13.0, texto, w - 46.0);
    let alto = (lineas.len() as f32 * 18.0 + 18.0).max(42.0);
    p.rect(x, y, w, alto, 12.0, [color[0], color[1], color[2], 46]);
    p.icono(I_AVISO, x + 19.0, y + 20.0, 18.0, color);
    for (i, l) in lineas.iter().enumerate() {
        p.texto(l, x + 36.0, y + 18.0 + i as f32 * 18.0, 13.0, NORMAL, BLANCO, 0.0);
    }
    y + alto
}

#[allow(clippy::too_many_arguments)]
fn boton(p: &mut Pintor, z: &mut Vec<(Caja, Zona)>, enc: Option<Zona>, zona: Zona, icono: u32, texto: &str, activo: bool, x: f32, w: f32, y: f32) -> f32 {
    let fondo = if activo && enc == Some(zona) { BOTON_ENCIMA } else { BOTON };
    let tinta = if activo { BLANCO } else { APAGADO };
    p.rect(x, y, w, 38.0, 12.0, fondo);
    p.icono(icono, x + 20.0, y + 19.0, 19.0, tinta);
    p.texto(texto, x + 40.0, y + 19.0, 13.5, NORMAL, tinta, 0.0);
    if activo {
        z.push((Caja { x, y, w, h: 38.0 }, zona));
    }
    y + 46.0
}

fn mini_boton(p: &mut Pintor, z: &mut Vec<(Caja, Zona)>, enc: Option<Zona>, zona: Zona, texto: &str, x: f32, y: f32) {
    p.rect(x, y, 30.0, 24.0, 8.0, if enc == Some(zona) { BOTON_ENCIMA } else { BOTON });
    p.texto(texto, x + 15.0, y + 12.0, 15.0, NEGRITA, BLANCO, 0.5);
    z.push((Caja { x, y, w: 30.0, h: 24.0 }, zona));
}

fn boton_icono(p: &mut Pintor, z: &mut Vec<(Caja, Zona)>, enc: Option<Zona>, zona: Zona, icono: u32, cx: f32, cy: f32) {
    if enc == Some(zona) {
        p.circulo(cx, cy, 14.0, BOTON_ENCIMA);
    }
    p.icono(icono, cx, cy, 18.0, GRIS);
    z.push((Caja { x: cx - 14.0, y: cy - 14.0, w: 28.0, h: 28.0 }, zona));
}

/// Pasa el lienzo a la ventana con su transparencia (centrada arriba).
fn presentar(hwnd: HWND, lienzo: &Pixmap, pantalla_w: i32) {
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
            let pos = POINT { x: (pantalla_w - w) / 2, y: 0 };
            let tam = SIZE { cx: w, cy: h };
            let origen = POINT { x: 0, y: 0 };
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, pantalla, &pos, &tam, mem, &origen, 0, &mezcla, ULW_ALPHA);
            SelectObject(mem, viejo);
            DeleteObject(bmp);
        }
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), pantalla);
    }
}

fn avisar_ventana() {
    let h = VENTANA.load(Ordering::SeqCst);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_DATOS, 0, 0) };
    }
}

/// Mide en segundo plano: CPU y RAM cada 3 s (baratas), el disco por dentro cada 10 min (corre un contenedor).
fn trabajador(datos: Arc<Mutex<Datos>>, rx: Receiver<Accion>) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new();
    let nucleos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let mut ultima_medida: Option<Instant> = None;
    let mut ultima_tarea: Option<Instant> = None;
    let mut ausente = 0;
    let cambiar = |f: &dyn Fn(&mut Datos)| {
        if let Ok(mut d) = datos.lock() {
            f(&mut d);
        }
        avisar_ventana();
    };
    loop {
        let accion = rx.recv_timeout(Duration::from_secs(3)).ok();
        sys.refresh_memory();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_memory());
        let (mut ram, mut cpu, mut docker) = (0u64, 0f32, false);
        for pr in sys.processes().values() {
            let n = pr.name().to_string_lossy();
            if n.to_ascii_lowercase().starts_with("vmmem") {
                ram += pr.memory();
                cpu += pr.cpu_usage();
            }
            docker |= sistema::es_docker(&n);
        }
        ausente = if docker { 0 } else { ausente + 1 };
        let total = sys.total_memory();
        let vhdx = sistema::tam_vhdx();
        cambiar(&|d| {
            d.ram = ram;
            d.ram_total = total;
            d.cpu = (cpu / nucleos).clamp(0.0, 100.0);
            d.vhdx = vhdx;
            d.cerrar = ausente >= 2 && std::env::var_os("VIGIA_PRUEBA").is_none();
        });
        if ultima_tarea.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            let t = sistema::tarea_instalada();
            cambiar(&|d| d.tarea = Some(t));
            ultima_tarea = Some(Instant::now());
        }

        if let Some(a) = accion {
            let (texto, args): (&'static str, &[&str]) = match a {
                Accion::LimpiarCache => ("Borrando la caché de compilación", &["builder", "prune", "-a", "-f"]),
                Accion::LimpiarImagenes => ("Borrando imágenes sin uso", &["image", "prune", "-a", "-f"]),
                Accion::CerrarYCompactar => {
                    config::cambiar_estado(|e| e.forzar = true);
                    ("Cerrando Docker", &["desktop", "stop"])
                }
                Accion::Permiso => {
                    sistema::como_admin("--instalar");
                    ultima_tarea = Some(Instant::now() - Duration::from_secs(50));
                    continue;
                }
            };
            cambiar(&|d| d.trabajando = Some(texto));
            sistema::oculto("docker", args);
            cambiar(&|d| d.trabajando = None);
            ultima_medida = None;
        }
        if ultima_medida.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) && sistema::motor_listo() {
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
