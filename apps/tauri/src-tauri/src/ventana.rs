use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    ipc::CapabilityBuilder, AppHandle, Manager, State, Url, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};

const NOMBRE: &str = "principal";
const URL_DIALO: &str = match option_env!("DIALO_URL") {
    Some(url) => url,
    None => "http://localhost:5173",
};

const PERMISOS: &[&str] = &[
    "allow-voz-entrar",
    "allow-voz-salir",
    "allow-voz-microfono",
    "allow-voz-estado",
    "allow-voz-dispositivos",
    "allow-voz-elegir-dispositivo",
    "allow-voz-probar-microfono",
    "allow-voz-supresion",
    "allow-voz-ajustes",
    "allow-voz-modo-tecla",
    "allow-voz-capturar-tecla",
    "allow-ventana-retener",
    "core:event:allow-listen",
    "core:event:allow-unlisten",
];

#[derive(Default)]
pub struct Retencion(AtomicBool);

#[tauri::command]
pub fn ventana_retener(retencion: State<'_, Retencion>, activa: bool) {
    retencion.0.store(activa, Ordering::Relaxed);
}

fn url_dialo() -> Url {
    Url::parse(URL_DIALO).expect("DIALO_URL no es válida")
}

pub fn autorizar(app: &AppHandle) -> tauri::Result<()> {
    let origen = url_dialo().origin().ascii_serialization();
    let permiso = PERMISOS.iter().fold(
        CapabilityBuilder::new("dialo")
            .local(false)
            .window(NOMBRE)
            .remote(format!("{origen}/*")),
        |capacidad, permiso| capacidad.permission(*permiso),
    );
    app.add_capability(permiso)
}

pub fn abierta(app: &AppHandle) -> bool {
    app.get_webview_window(NOMBRE).is_some()
}

pub fn mostrar(app: &AppHandle) {
    if let Some(ventana) = app.get_webview_window(NOMBRE) {
        let _ = ventana.show();
        let _ = ventana.unminimize();
        let _ = ventana.set_focus();
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || crear(&app));
}

fn crear(app: &AppHandle) {
    app.state::<Retencion>().0.store(false, Ordering::Relaxed);
    let url = url_dialo();
    let origen = url.origin();
    let creada = WebviewWindowBuilder::new(app, NOMBRE, WebviewUrl::External(url))
        .title("Dialo Lite")
        .inner_size(1280.0, 860.0)
        .min_inner_size(420.0, 600.0)
        .on_navigation(move |destino| destino.origin() == origen)
        .build();
    let Ok(ventana) = creada else { return };
    let app = app.clone();
    let propia = ventana.clone();
    ventana.on_window_event(move |evento| {
        if let WindowEvent::CloseRequested { api, .. } = evento {
            if app.state::<Retencion>().0.load(Ordering::Relaxed) {
                api.prevent_close();
                let _ = propia.hide();
            }
        }
    });
}
