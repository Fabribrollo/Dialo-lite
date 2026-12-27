use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::{ventana, voz::Voz};

pub fn crear(app: &AppHandle) -> tauri::Result<()> {
    let abrir = MenuItem::with_id(app, "abrir", "Abrir Dialo", true, None::<&str>)?;
    let microfono = MenuItem::with_id(
        app,
        "microfono",
        "Silenciar o activar micrófono",
        true,
        None::<&str>,
    )?;
    let colgar = MenuItem::with_id(app, "colgar", "Salir de la llamada", true, None::<&str>)?;
    let cerrar = MenuItem::with_id(app, "cerrar", "Cerrar Dialo", true, None::<&str>)?;
    let linea = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&abrir, &microfono, &colgar, &linea, &cerrar])?;

    let mut icono = TrayIconBuilder::with_id("dialo")
        .tooltip("Dialo Lite")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, evento| elegir(app, evento.id().as_ref()))
        .on_tray_icon_event(|icono, evento| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = evento
            {
                ventana::mostrar(icono.app_handle());
            }
        });
    if let Some(imagen) = app.default_window_icon() {
        icono = icono.icon(imagen.clone());
    }
    icono.build(app)?;
    Ok(())
}

fn elegir(app: &AppHandle, opcion: &str) {
    let app = app.clone();
    match opcion {
        "abrir" => ventana::mostrar(&app),
        "microfono" => {
            tauri::async_runtime::spawn(async move {
                let voz = app.state::<Voz>();
                let activo = !voz.microfono_activo();
                let _ = voz.microfono(&app, activo).await;
            });
        }
        "colgar" => {
            tauri::async_runtime::spawn(async move {
                app.state::<Voz>().salir(&app, Some("SALIDA_BANDEJA")).await;
            });
        }
        "cerrar" => {
            tauri::async_runtime::spawn(async move {
                app.state::<Voz>().salir(&app, Some("SALIDA_BANDEJA")).await;
                app.exit(0);
            });
        }
        _ => {}
    }
}
