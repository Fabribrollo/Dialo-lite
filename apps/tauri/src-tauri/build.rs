const COMANDOS: &[&str] = &[
    "voz_entrar",
    "voz_salir",
    "voz_microfono",
    "voz_estado",
    "voz_dispositivos",
    "voz_elegir_dispositivo",
    "voz_probar_microfono",
    "voz_supresion",
    "voz_ajustes",
    "voz_modo_tecla",
    "voz_capturar_tecla",
    "ventana_retener",
];

fn main() {
    println!("cargo:rerun-if-env-changed=DIALO_URL");
    let manifiesto = tauri_build::AppManifest::new().commands(COMANDOS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifiesto))
        .expect("no se pudo preparar la app");
}
