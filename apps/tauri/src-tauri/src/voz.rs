use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use livekit::{
    options::TrackPublishOptions, prelude::*, PlatformAudio, PlayoutDeviceId, RecordingDeviceId,
};
use serde::Serialize;
use serde_json::Value;
use tauri::{async_runtime, AppHandle, Emitter, Manager, State};
use tokio::{sync::mpsc::UnboundedReceiver, time};

use crate::{ajustes, ruido, ventana};

const EVENTO: &str = "voz:estado";
const EVENTO_NIVEL: &str = "voz:nivel";
const LECTURA_NIVEL: Duration = Duration::from_millis(60);
const DURACION_PRUEBA: Duration = Duration::from_secs(60);
const SIN_AUDIO: &str = "No se encontró un micrófono o una salida de audio.";

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Conexion {
    #[default]
    Desconectado,
    Conectando,
    Conectado,
    Reconectando,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Participante {
    id_usuario: Option<i64>,
    nombre: String,
    local: bool,
    microfono: bool,
    hablando: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    estado: Conexion,
    canal: Option<Value>,
    permisos: Vec<String>,
    desde: Option<u64>,
    participantes: Vec<Participante>,
    razon: Option<String>,
    aviso: Option<String>,
}

struct Prueba {
    audio: PlatformAudio,
    inicio: Instant,
}

#[derive(Default)]
struct Datos {
    intento: u64,
    estado: Estado,
    microfono: bool,
    apretada: bool,
    sala: Option<Arc<Room>>,
    audio: Option<PlatformAudio>,
    pista: Option<LocalAudioTrack>,
    prueba: Option<Prueba>,
}

#[derive(Default)]
pub struct Voz(Mutex<Datos>);

#[derive(Serialize)]
pub struct Dispositivo {
    id: String,
    nombre: String,
}

#[derive(Serialize)]
pub struct Dispositivos {
    entradas: Vec<Dispositivo>,
    salidas: Vec<Dispositivo>,
}

fn ahora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |tiempo| tiempo.as_millis() as u64)
}

fn id_usuario(identidad: &str) -> Option<i64> {
    identidad.strip_prefix("usuario-")?.parse().ok()
}

fn abrir_audio(app: &AppHandle) -> Option<PlatformAudio> {
    let audio = PlatformAudio::new().ok()?;
    let ajustes = ajustes::leer(app);
    if let Some(entrada) = elegido(
        &ajustes.entrada,
        audio.recording_devices().map(|d| d.id.to_string()),
    ) {
        let _ = audio.set_recording_device(&RecordingDeviceId::from_unchecked_guid(&entrada));
    }
    if let Some(salida) = elegido(
        &ajustes.salida,
        audio.playout_devices().map(|d| d.id.to_string()),
    ) {
        let _ = audio.set_playout_device(&PlayoutDeviceId::from_unchecked_guid(&salida));
    }
    Some(audio)
}

fn elegido(
    guardado: &Option<String>,
    mut disponibles: impl Iterator<Item = String>,
) -> Option<String> {
    let guardado = guardado.as_ref()?;
    disponibles.find(|id| id == guardado)
}

fn escuchar_microfono(publicacion: &RemoteTrackPublication) {
    if publicacion.source() == TrackSource::Microphone {
        publicacion.set_subscribed(true);
    }
}

fn leer_participantes(sala: &Room, microfono: bool) -> Vec<Participante> {
    let local = sala.local_participant();
    let propio = Participante {
        id_usuario: id_usuario(local.identity().as_str()),
        nombre: local.name(),
        local: true,
        microfono,
        hablando: microfono && local.is_speaking(),
    };
    let mut otros: Vec<_> = sala
        .remote_participants()
        .into_values()
        .map(|persona| Participante {
            id_usuario: id_usuario(persona.identity().as_str()),
            nombre: persona.name(),
            local: false,
            microfono: persona
                .track_publications()
                .values()
                .any(|pista| pista.source() == TrackSource::Microphone && !pista.is_muted()),
            hablando: persona.is_speaking(),
        })
        .collect();
    otros.sort_by_key(|persona| persona.id_usuario);
    std::iter::once(propio).chain(otros).collect()
}

impl Voz {
    fn cambiar<T>(&self, app: &AppHandle, cambio: impl FnOnce(&mut Datos) -> T) -> T {
        let mut datos = self.0.lock().unwrap();
        let resultado = cambio(&mut datos);
        if let Some(sala) = &datos.sala {
            let abierto = datos.microfono && datos.pista.is_some();
            datos.estado.participantes = leer_participantes(sala, abierto);
        }
        let _ = app.emit(EVENTO, &datos.estado);
        resultado
    }

    fn cambiar_intento(
        &self,
        app: &AppHandle,
        intento: u64,
        cambio: impl FnOnce(&mut Datos),
    ) -> bool {
        if self.0.lock().unwrap().intento != intento {
            return false;
        }
        self.cambiar(app, cambio);
        true
    }

    pub fn estado(&self) -> Estado {
        self.0.lock().unwrap().estado.clone()
    }

    pub fn en_llamada(&self) -> bool {
        self.0.lock().unwrap().sala.is_some()
    }

    pub fn microfono_activo(&self) -> bool {
        self.0.lock().unwrap().microfono
    }

    pub fn apretar(&self, app: &AppHandle, apretada: bool) {
        self.0.lock().unwrap().apretada = apretada;
        self.aplicar_microfono(app);
    }

    pub fn aplicar_microfono(&self, app: &AppHandle) {
        let modo_tecla = ajustes::leer(app).modo_tecla;
        let (pista, abierta) = {
            let datos = self.0.lock().unwrap();
            let abierta = datos.microfono && (!modo_tecla || datos.apretada);
            (datos.pista.clone(), abierta)
        };
        let Some(pista) = pista else { return };
        let tokio = async_runtime::handle();
        let _contexto = tokio.inner().enter();
        if abierta {
            pista.unmute();
        } else {
            pista.mute();
        }
    }

    fn probar(&self, app: &AppHandle) -> Result<Instant, String> {
        self.terminar_prueba();
        let audio = abrir_audio(app).ok_or(SIN_AUDIO)?;
        audio
            .start_recording()
            .map_err(|_| "No se pudo usar el micrófono.")?;
        let inicio = Instant::now();
        self.0.lock().unwrap().prueba = Some(Prueba { audio, inicio });
        Ok(inicio)
    }

    fn terminar_prueba(&self) {
        let mut datos = self.0.lock().unwrap();
        let prueba = datos.prueba.take();
        if let (Some(prueba), true) = (prueba, datos.pista.is_none()) {
            let _ = prueba.audio.stop_recording();
        }
    }

    fn en_prueba(&self, inicio: Instant) -> bool {
        self.0
            .lock()
            .unwrap()
            .prueba
            .as_ref()
            .is_some_and(|prueba| prueba.inicio == inicio)
    }

    async fn publicar(&self, app: &AppHandle) -> Result<(), String> {
        let (sala, fuente) = {
            let mut datos = self.0.lock().unwrap();
            let Some(sala) = datos.sala.clone() else {
                return Ok(());
            };
            if datos.pista.is_some() {
                return Ok(());
            }
            if datos.audio.is_none() {
                datos.audio = abrir_audio(app);
            }
            (sala, datos.audio.as_ref().ok_or(SIN_AUDIO)?.rtc_source())
        };
        let pista = LocalAudioTrack::create_audio_track("microfono", fuente);
        pista.mute();
        let opciones = TrackPublishOptions {
            source: TrackSource::Microphone,
            dtx: true,
            red: true,
            ..Default::default()
        };
        sala.local_participant()
            .publish_track(LocalTrack::Audio(pista.clone()), opciones)
            .await
            .map_err(|_| "No se pudo activar el micrófono.")?;
        let mut datos = self.0.lock().unwrap();
        if datos
            .sala
            .as_ref()
            .is_some_and(|actual| Arc::ptr_eq(actual, &sala))
        {
            datos.pista = Some(pista);
        }
        Ok(())
    }

    pub async fn microfono(&self, app: &AppHandle, activo: bool) -> Result<(), String> {
        if activo {
            self.publicar(app).await?;
        }
        self.0.lock().unwrap().microfono = activo;
        self.aplicar_microfono(app);
        self.cambiar(app, |datos| datos.estado.aviso = None);
        Ok(())
    }

    fn soltar(&self, app: &AppHandle, razon: Option<&str>) -> Option<Arc<Room>> {
        self.cambiar(app, |datos| {
            datos.intento += 1;
            datos.microfono = false;
            datos.apretada = false;
            datos.pista = None;
            datos.audio = None;
            datos.estado = Estado {
                razon: razon.map(str::to_string),
                ..Default::default()
            };
            datos.sala.take()
        })
    }

    pub async fn salir(&self, app: &AppHandle, razon: Option<&str>) {
        if let Some(sala) = self.soltar(app, razon) {
            let _ = sala.close().await;
        }
    }

    async fn entrar(
        &self,
        app: &AppHandle,
        url: &str,
        token: &str,
        canal: Value,
        permisos: Vec<String>,
        microfono: bool,
    ) -> Result<(), String> {
        self.salir(app, Some("CAMBIO")).await;
        let puede_hablar = permisos.iter().any(|permiso| permiso == "HABLAR");
        let intento = self.cambiar(app, |datos| {
            datos.intento += 1;
            datos.audio = abrir_audio(app);
            datos.estado = Estado {
                estado: Conexion::Conectando,
                canal: Some(canal),
                permisos,
                aviso: datos.audio.is_none().then(|| SIN_AUDIO.to_string()),
                ..Default::default()
            };
            datos.intento
        });

        let mut opciones = RoomOptions::default();
        opciones.auto_subscribe = false;
        let (sala, eventos) = match Room::connect(url, token, opciones).await {
            Ok(conexion) => conexion,
            Err(_) => {
                if self.0.lock().unwrap().intento == intento {
                    self.soltar(app, Some("SIN_CONEXION"));
                }
                return Err("No se pudo conectar con el servidor de llamadas.".into());
            }
        };
        let sala = Arc::new(sala);
        let vigente = self.cambiar_intento(app, intento, |datos| {
            datos.sala = Some(sala.clone());
            datos.estado.estado = Conexion::Conectado;
            datos.estado.desde = Some(ahora());
        });
        if !vigente {
            let _ = sala.close().await;
            return Err("Saliste antes de terminar de conectar.".into());
        }
        for persona in sala.remote_participants().into_values() {
            persona
                .track_publications()
                .values()
                .for_each(escuchar_microfono);
        }
        async_runtime::spawn(seguir(app.clone(), intento, eventos));
        if microfono && puede_hablar {
            if let Err(aviso) = self.microfono(app, true).await {
                self.cambiar_intento(app, intento, |datos| datos.estado.aviso = Some(aviso));
            }
        }
        Ok(())
    }
}

async fn medir(app: AppHandle, inicio: Instant) {
    let voz = app.state::<Voz>();
    while voz.en_prueba(inicio) {
        if inicio.elapsed() > DURACION_PRUEBA || !ventana::abierta(&app) {
            voz.terminar_prueba();
            break;
        }
        let _ = app.emit(EVENTO_NIVEL, ruido::nivel());
        time::sleep(LECTURA_NIVEL).await;
    }
    if voz.0.lock().unwrap().prueba.is_none() {
        let _ = app.emit(EVENTO_NIVEL, ());
    }
}

async fn seguir(app: AppHandle, intento: u64, mut eventos: UnboundedReceiver<RoomEvent>) {
    let voz = app.state::<Voz>();
    while let Some(evento) = eventos.recv().await {
        let vigente = match evento {
            RoomEvent::TrackPublished { publication, .. } => {
                escuchar_microfono(&publication);
                voz.cambiar_intento(&app, intento, |_| {})
            }
            RoomEvent::ParticipantConnected(_)
            | RoomEvent::ParticipantDisconnected(_)
            | RoomEvent::TrackUnpublished { .. }
            | RoomEvent::TrackMuted { .. }
            | RoomEvent::TrackUnmuted { .. }
            | RoomEvent::ActiveSpeakersChanged { .. } => voz.cambiar_intento(&app, intento, |_| {}),
            RoomEvent::Reconnecting => voz.cambiar_intento(&app, intento, |datos| {
                datos.estado.estado = Conexion::Reconectando;
            }),
            RoomEvent::Reconnected => voz.cambiar_intento(&app, intento, |datos| {
                datos.estado.estado = Conexion::Conectado;
            }),
            RoomEvent::Disconnected { reason } => {
                if voz.0.lock().unwrap().intento == intento {
                    voz.salir(&app, Some(reason.as_str_name())).await;
                }
                return;
            }
            _ => true,
        };
        if !vigente {
            return;
        }
    }
}

#[tauri::command]
pub async fn voz_entrar(
    app: AppHandle,
    voz: State<'_, Voz>,
    url: String,
    token: String,
    canal: Value,
    permisos: Vec<String>,
    microfono: bool,
) -> Result<Estado, String> {
    voz.entrar(&app, &url, &token, canal, permisos, microfono)
        .await?;
    Ok(voz.estado())
}

#[tauri::command]
pub async fn voz_salir(app: AppHandle, voz: State<'_, Voz>) -> Result<(), String> {
    voz.salir(&app, None).await;
    Ok(())
}

#[tauri::command]
pub async fn voz_microfono(
    app: AppHandle,
    voz: State<'_, Voz>,
    activo: bool,
) -> Result<Estado, String> {
    voz.microfono(&app, activo).await?;
    Ok(voz.estado())
}

#[tauri::command]
pub fn voz_estado(voz: State<'_, Voz>) -> Estado {
    voz.estado()
}

#[tauri::command(async)]
pub fn voz_dispositivos() -> Result<Dispositivos, String> {
    let audio = PlatformAudio::new().map_err(|_| SIN_AUDIO)?;
    let entradas = audio
        .recording_devices()
        .map(|d| Dispositivo {
            id: d.id.to_string(),
            nombre: d.name,
        })
        .collect();
    let salidas = audio
        .playout_devices()
        .map(|d| Dispositivo {
            id: d.id.to_string(),
            nombre: d.name,
        })
        .collect();
    Ok(Dispositivos { entradas, salidas })
}

#[tauri::command(async)]
pub fn voz_elegir_dispositivo(
    app: AppHandle,
    voz: State<'_, Voz>,
    tipo: String,
    id: String,
) -> Result<ajustes::Ajustes, String> {
    let entrada = tipo == "entrada";
    let elegido = Some(id.clone()).filter(|id| !id.is_empty());
    let audio = {
        let datos = voz.0.lock().unwrap();
        let prueba = datos.prueba.as_ref().map(|prueba| &prueba.audio);
        datos.audio.as_ref().or(prueba).cloned()
    };
    if let (Some(audio), true) = (audio, elegido.is_some()) {
        let cambio = if entrada {
            audio.switch_recording_device(&RecordingDeviceId::from_unchecked_guid(&id))
        } else {
            audio.switch_playout_device(&PlayoutDeviceId::from_unchecked_guid(&id))
        };
        cambio.map_err(|_| "No se pudo usar ese dispositivo.")?;
    }
    ajustes::cambiar(&app, |ajustes| {
        if entrada {
            ajustes.entrada = elegido;
        } else {
            ajustes.salida = elegido;
        }
    })
}

#[tauri::command(async)]
pub fn voz_probar_microfono(
    app: AppHandle,
    voz: State<'_, Voz>,
    activa: bool,
) -> Result<(), String> {
    if activa {
        let inicio = voz.probar(&app)?;
        async_runtime::spawn(medir(app.clone(), inicio));
    } else {
        voz.terminar_prueba();
    }
    Ok(())
}
