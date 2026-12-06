// Ícono del .exe (Explorador, acceso directo).
fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icono.ico");
        r.compile().expect("no se pudo poner el ícono");
    }
}
