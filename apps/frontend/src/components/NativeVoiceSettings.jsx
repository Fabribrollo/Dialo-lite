import { useEffect, useState } from 'react';
import { BentoCard } from './ui/Bento.jsx';
import Button from './ui/Button.jsx';
import Field from './ui/Field.jsx';
import MicrophoneTest from './MicrophoneTest.jsx';
import { avisar } from './shell/systemToastsStore.js';
import { ajustesVoz, capturarTecla, dispositivosVoz, elegirDispositivoVoz, modoTecla, supresionVoz } from '../services/nativeVoice.js';

const nombreTecla = (tecla) => tecla?.replace(/^Mouse(\d)$/, 'Botón $1 del mouse') ?? 'Sin tecla';

export default function NativeVoiceSettings() {
  const [ajustes, setAjustes] = useState(null);
  const [dispositivos, setDispositivos] = useState({ entradas: [], salidas: [] });
  const [capturando, setCapturando] = useState(false);

  const avisarError = (e) => avisar({ tipo: 'error', texto: e.message });

  useEffect(() => {
    ajustesVoz().then(setAjustes).catch(avisarError);
    dispositivosVoz().then(setDispositivos).catch(avisarError);
  }, []);

  const guardar = (cambio) => cambio.then(setAjustes).catch(avisarError);

  async function elegirTecla() {
    setCapturando(true);
    await guardar(capturarTecla());
    setCapturando(false);
  }

  if (!ajustes) return null;

  const selector = (label, tipo, opciones) => (
    <Field as="select" label={label} value={ajustes[tipo] ?? ''} onChange={(e) => guardar(elegirDispositivoVoz(tipo, e.target.value))}>
      <option value="">Predeterminado</option>
      {opciones.map(({ id, nombre }) => <option key={id} value={id}>{nombre}</option>)}
    </Field>
  );

  return (
    <BentoCard className="notification-settings" aria-labelledby="voz-titulo">
      <header className="set-head"><h2 id="voz-titulo">Voz</h2></header>
      {selector('Micrófono', 'entrada', dispositivos.entradas)}
      {selector('Salida', 'salida', dispositivos.salidas)}
      <button type="button" className="setting-toggle" role="switch" aria-checked={ajustes.supresion} onClick={() => guardar(supresionVoz(!ajustes.supresion))}>
        <span><strong>Supresión de ruido</strong></span>
        <span className={`act-toggle ${ajustes.supresion ? 'on' : ''}`} aria-hidden="true" />
      </button>
      <MicrophoneTest onError={avisarError} />
      <button type="button" className="setting-toggle" role="switch" aria-checked={ajustes.modoTecla} disabled={!ajustes.tecla} onClick={() => guardar(modoTecla(!ajustes.modoTecla))}>
        <span><strong>Tecla para hablar</strong><small>{nombreTecla(ajustes.tecla)}</small></span>
        <span className={`act-toggle ${ajustes.modoTecla ? 'on' : ''}`} aria-hidden="true" />
      </button>
      <Button variant="secundario" disabled={capturando} onClick={elegirTecla}>{capturando ? 'Apretá una tecla' : 'Elegir tecla'}</Button>
    </BentoCard>
  );
}
