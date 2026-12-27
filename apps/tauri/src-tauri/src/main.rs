#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ajustes;
mod bandeja;
mod ruido;
mod tecla;
mod ventana;
mod voz;

use tauri::RunEvent;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            ventana::mostrar(app);
        }))
        .manage(voz::Voz::default())
        .manage(ventana::Retencion::default())
        .invoke_handler(tauri::generate_handler![
            voz::voz_entrar,
            voz::voz_salir,
            voz::voz_microfono,
            voz::voz_estado,
            voz::voz_dispositivos,
            voz::voz_elegir_dispositivo,
            voz::voz_probar_microfono,
            ruido::voz_supresion,
            tecla::voz_ajustes,
            tecla::voz_modo_tecla,
            tecla::voz_capturar_tecla,
            ventana::ventana_retener,
        ])
        .setup(|app| {
            ajustes::iniciar(app.handle());
            ruido::iniciar(app.handle());
            ventana::autorizar(app.handle())?;
            bandeja::crear(app.handle())?;
            tecla::iniciar(app.handle().clone());
            ventana::mostrar(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Dialo")
        .run(|_, evento| {
            if let RunEvent::ExitRequested {
                code: None, api, ..
            } = evento
            {
                api.prevent_exit();
            }
        });
}
