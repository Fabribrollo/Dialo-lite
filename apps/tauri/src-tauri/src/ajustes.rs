use std::{fs, path::PathBuf, sync::Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ajustes {
    pub modo_tecla: bool,
    pub tecla: Option<String>,
    pub entrada: Option<String>,
    pub salida: Option<String>,
    pub supresion: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            modo_tecla: false,
            tecla: None,
            entrada: None,
            salida: None,
            supresion: true,
        }
    }
}

pub struct Guardados {
    archivo: Option<PathBuf>,
    valor: Mutex<Ajustes>,
}

pub fn iniciar(app: &AppHandle) {
    let archivo = app
        .path()
        .app_config_dir()
        .ok()
        .map(|carpeta| carpeta.join("ajustes.json"));
    let valor = archivo
        .as_ref()
        .and_then(|ruta| fs::read(ruta).ok())
        .and_then(|datos| serde_json::from_slice(&datos).ok())
        .unwrap_or_default();
    app.manage(Guardados {
        archivo,
        valor: Mutex::new(valor),
    });
}

pub fn leer(app: &AppHandle) -> Ajustes {
    app.state::<Guardados>().valor.lock().unwrap().clone()
}

pub fn cambiar(app: &AppHandle, cambio: impl FnOnce(&mut Ajustes)) -> Result<Ajustes, String> {
    let guardados = app.state::<Guardados>();
    let mut valor = guardados.valor.lock().unwrap();
    cambio(&mut valor);
    let nuevo = valor.clone();
    let archivo = guardados
        .archivo
        .as_ref()
        .ok_or("No se pudieron guardar los ajustes.")?;
    archivo
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|_| fs::write(archivo, serde_json::to_vec_pretty(&nuevo)?))
        .map_err(|_| "No se pudieron guardar los ajustes.".to_string())?;
    Ok(nuevo)
}
