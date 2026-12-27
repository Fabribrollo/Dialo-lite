import { useEffect, useState } from 'react';
import Button from './ui/Button.jsx';
import { escucharNivel, probarMicrofono } from '../services/nativeVoice.js';
import './microphoneTest.css';

const BARRAS = Array.from({ length: 32 }, (_, i) => i);

export default function MicrophoneTest({ onError }) {
  const [nivel, setNivel] = useState(null);
  const probando = nivel !== null;
  const encendidas = Math.round((nivel ?? 0) * BARRAS.length);

  useEffect(() => {
    if (!probando) return undefined;
    const dejar = escucharNivel(setNivel);
    probarMicrofono(true).catch((e) => { setNivel(null); onError(e); });
    return () => {
      dejar();
      probarMicrofono(false).catch(() => {});
    };
  }, [probando]);

  return (
    <div className="mic-test">
      <Button variant="secundario" onClick={() => setNivel(probando ? null : 0)}>{probando ? 'Terminar' : 'Probar micrófono'}</Button>
      <div className="mic-test-bars" role="meter" aria-label="Nivel del micrófono" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round((nivel ?? 0) * 100)}>
        {BARRAS.map((i) => <span key={i} className={i < encendidas ? 'on' : undefined} />)}
      </div>
    </div>
  );
}
