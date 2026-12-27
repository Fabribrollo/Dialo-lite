use std::{
    sync::mpsc::{self, Receiver, Sender},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use device_query::{DeviceQuery, DeviceState};
use tauri::{AppHandle, Manager, State};

use crate::{
    ajustes::{self, Ajustes},
    voz::Voz,
};

const LECTURA: Duration = Duration::from_millis(15);
const REPOSO: Duration = Duration::from_millis(200);
const COLA: Duration = Duration::from_millis(200);
const ESPERA_CAPTURA: Duration = Duration::from_secs(10);

pub struct Capturas(Mutex<Sender<Sender<String>>>);

pub fn iniciar(app: AppHandle) {
    let (enviar, recibir) = mpsc::channel();
    app.manage(Capturas(Mutex::new(enviar)));
    thread::spawn(move || vigilar(app, recibir));
}

fn apretadas(teclado: &DeviceState) -> Vec<String> {
    let teclas = teclado
        .get_keys()
        .into_iter()
        .map(|tecla| format!("{tecla:?}"));
    let botones = teclado
        .get_mouse()
        .button_pressed
        .into_iter()
        .enumerate()
        .filter(|(boton, apretado)| *apretado && *boton >= 3)
        .map(|(boton, _)| format!("Mouse{boton}"));
    teclas.chain(botones).collect()
}

fn vigilar(app: AppHandle, capturas: Receiver<Sender<String>>) {
    let Some(teclado) = DeviceState::checked_new() else {
        return;
    };
    let mut hablando = false;
    let mut ultima = Instant::now();
    loop {
        if let Ok(responder) = capturas.try_recv() {
            capturar(&teclado, responder);
        }
        let voz = app.state::<Voz>();
        let ajustes = ajustes::leer(&app);
        let tecla = ajustes
            .tecla
            .filter(|_| ajustes.modo_tecla && voz.en_llamada());
        let Some(tecla) = tecla else {
            if hablando {
                hablando = false;
                voz.apretar(&app, false);
            }
            thread::sleep(REPOSO);
            continue;
        };
        if apretadas(&teclado).contains(&tecla) {
            ultima = Instant::now();
            if !hablando {
                hablando = true;
                voz.apretar(&app, true);
            }
        } else if hablando && ultima.elapsed() >= COLA {
            hablando = false;
            voz.apretar(&app, false);
        }
        thread::sleep(LECTURA);
    }
}

fn capturar(teclado: &DeviceState, responder: Sender<String>) {
    let inicio = Instant::now();
    let mut previas = apretadas(teclado);
    while inicio.elapsed() < ESPERA_CAPTURA {
        let ahora = apretadas(teclado);
        if let Some(nueva) = ahora.iter().find(|tecla| !previas.contains(tecla)) {
            let _ = responder.send(nueva.clone());
            return;
        }
        previas = ahora;
        thread::sleep(LECTURA);
    }
}

#[tauri::command]
pub fn voz_ajustes(app: AppHandle) -> Ajustes {
    ajustes::leer(&app)
}

#[tauri::command]
pub fn voz_modo_tecla(app: AppHandle, activo: bool) -> Result<Ajustes, String> {
    let nuevos = ajustes::cambiar(&app, |ajustes| ajustes.modo_tecla = activo)?;
    app.state::<Voz>().aplicar_microfono(&app);
    Ok(nuevos)
}

#[tauri::command(async)]
pub fn voz_capturar_tecla(
    app: AppHandle,
    capturas: State<'_, Capturas>,
) -> Result<Ajustes, String> {
    let (enviar, recibir) = mpsc::channel();
    capturas
        .0
        .lock()
        .unwrap()
        .send(enviar)
        .map_err(|_| "No se puede leer el teclado.")?;
    let tecla = recibir
        .recv_timeout(ESPERA_CAPTURA + Duration::from_secs(1))
        .map_err(|_| "No se apretó ninguna tecla.")?;
    ajustes::cambiar(&app, |ajustes| ajustes.tecla = Some(tecla))
}
