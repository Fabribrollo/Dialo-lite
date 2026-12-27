use std::{
    slice,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Mutex,
    },
};

use nnnoiseless::DenoiseState;
use tauri::AppHandle;

use crate::ajustes::{self, Ajustes};

const PROBABILIDAD_VOZ: f32 = 0.5;
const CUADROS_COLA: u32 = 40;
const GANANCIA_CERRADA: f32 = 0.05;
const PASO_CIERRE: f32 = 0.05;
const PISO_DB: f32 = -60.0;

static SUPRESION: AtomicBool = AtomicBool::new(true);
static NIVEL: AtomicU32 = AtomicU32::new(0);
static MOTOR: Mutex<Option<Motor>> = Mutex::new(None);

extern "C" {
    fn dialo_filtro_captura(filtro: extern "C" fn(*mut f32));
}

struct Motor {
    red: Box<DenoiseState<'static>>,
    entrada: [f32; DenoiseState::FRAME_SIZE],
    sin_voz: u32,
    ganancia: f32,
}

impl Motor {
    fn nuevo() -> Self {
        Self {
            red: DenoiseState::new(),
            entrada: [0.0; DenoiseState::FRAME_SIZE],
            sin_voz: 0,
            ganancia: 1.0,
        }
    }

    fn limpiar(&mut self, muestras: &mut [f32]) {
        self.entrada.copy_from_slice(muestras);
        let voz = self.red.process_frame(muestras, &self.entrada);
        self.sin_voz = if voz >= PROBABILIDAD_VOZ {
            0
        } else {
            self.sin_voz.saturating_add(1)
        };
        let previa = self.ganancia;
        self.ganancia = if self.sin_voz < CUADROS_COLA {
            1.0
        } else {
            (previa - PASO_CIERRE).max(GANANCIA_CERRADA)
        };
        let salto = (self.ganancia - previa) / muestras.len() as f32;
        for (i, muestra) in muestras.iter_mut().enumerate() {
            *muestra *= previa + salto * i as f32;
        }
    }
}

extern "C" fn filtrar(muestras: *mut f32) {
    let muestras = unsafe { slice::from_raw_parts_mut(muestras, DenoiseState::FRAME_SIZE) };
    if let Ok(mut motor) = MOTOR.try_lock() {
        if SUPRESION.load(Ordering::Relaxed) {
            motor.get_or_insert_with(Motor::nuevo).limpiar(muestras);
        } else {
            *motor = None;
        }
    }
    let energia = muestras.iter().map(|m| m * m).sum::<f32>() / muestras.len() as f32;
    NIVEL.store(energia.sqrt().to_bits(), Ordering::Relaxed);
}

pub fn iniciar(app: &AppHandle) {
    SUPRESION.store(ajustes::leer(app).supresion, Ordering::Relaxed);
    unsafe { dialo_filtro_captura(filtrar) };
}

pub fn nivel() -> f32 {
    let volumen = f32::from_bits(NIVEL.swap(0, Ordering::Relaxed));
    let decibeles = 20.0 * (volumen / 32768.0).max(1e-6).log10();
    (1.0 - decibeles / PISO_DB).clamp(0.0, 1.0)
}

#[tauri::command]
pub fn voz_supresion(app: AppHandle, activa: bool) -> Result<Ajustes, String> {
    let nuevos = ajustes::cambiar(&app, |ajustes| ajustes.supresion = activa)?;
    SUPRESION.store(activa, Ordering::Relaxed);
    Ok(nuevos)
}
