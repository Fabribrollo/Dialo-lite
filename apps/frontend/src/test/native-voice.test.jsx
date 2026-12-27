import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import MicrophoneTest from '../components/MicrophoneTest.jsx';
import NativeVoiceSettings from '../components/NativeVoiceSettings.jsx';
import { CallProvider } from '../context/CallContext.jsx';
import { useCall } from '../hooks/useCall.js';
import { joinCall, leaveCall } from '../services/callsService.js';

vi.mock('../services/callsService.js', () => ({ joinCall: vi.fn(), leaveCall: vi.fn() }));

const canal = { id: 2, nombre: 'charla', tipo: 'VOZ' };
const permisos = ['VER', 'HABLAR', 'CAMARA'];
const vacio = { estado: 'DESCONECTADO', canal: null, permisos: [], desde: null, participantes: [], razon: null, aviso: null };
const conectado = (microfono = true) => ({
  ...vacio, estado: 'CONECTADO', canal, permisos, desde: 1000,
  participantes: [{ idUsuario: 1, nombre: 'Fabri', local: true, microfono, hablando: false }],
});
let invoke, emitir, inicial;

function Panel() {
  const call = useCall();
  return <div>
    <p data-testid="estado">{call.estado}</p>
    <p data-testid="canal">{call.canal?.nombre ?? ''}</p>
    <p data-testid="error">{call.error?.message ?? ''}</p>
    <p data-testid="permisos">{call.misPermisos.join(',')}</p>
    <p data-testid="microfono">{call.microfono ? 'abierto' : 'cerrado'}</p>
    <button onClick={() => call.entrar(canal)}>Unirse</button>
    <button onClick={call.salir}>Salir</button>
    <button onClick={call.alternarMicrofono}>Micrófono</button>
  </div>;
}

const texto = (id) => screen.getByTestId(id).textContent;
const tocar = (name) => fireEvent.click(screen.getByRole('button', { name }));
const comandos = () => invoke.mock.calls.map(([comando]) => comando);

beforeEach(() => {
  inicial = vacio;
  invoke = vi.fn(async (comando, datos) => {
    if (comando === 'voz_estado') return inicial;
    if (comando === 'voz_entrar') return conectado(datos.microfono);
    if (comando === 'voz_microfono') return conectado(datos.activo);
    return null;
  });
  window.__TAURI__ = { core: { invoke }, event: { listen: vi.fn(async (_, fn) => { emitir = (payload) => act(async () => fn({ payload })); return vi.fn(); }) } };
  joinCall.mockReset().mockResolvedValue({ llamada: { url: 'wss://lk.test', token: 'tok', misPermisos: permisos } });
  leaveCall.mockReset().mockResolvedValue(null);
});
afterEach(() => { delete window.__TAURI__; });

async function entrar() {
  render(<CallProvider><Panel /></CallProvider>);
  tocar('Unirse');
  await waitFor(() => expect(texto('estado')).toBe('CONECTADO'));
}

it('entra por la app y no ofrece cámara', async () => {
  await entrar();
  expect(invoke).toHaveBeenCalledWith('voz_entrar', { url: 'wss://lk.test', token: 'tok', canal, permisos, microfono: true });
  expect(texto('microfono')).toBe('abierto');
  expect(texto('permisos')).toBe('VER,HABLAR');
});

it('silencia el micrófono en la app', async () => {
  await entrar();
  tocar('Micrófono');
  await waitFor(() => expect(texto('microfono')).toBe('cerrado'));
  expect(invoke).toHaveBeenCalledWith('voz_microfono', { activo: false });
});

it('al reabrir la ventana recupera la llamada en curso', async () => {
  inicial = conectado();
  render(<CallProvider><Panel /></CallProvider>);
  await waitFor(() => expect(texto('canal')).toBe('charla'));
  expect(texto('estado')).toBe('CONECTADO');
  expect(joinCall).not.toHaveBeenCalled();
});

it('salir desde la bandeja avisa al servidor', async () => {
  await entrar();
  await emitir({ ...vacio, razon: 'SALIDA_BANDEJA' });
  await waitFor(() => expect(texto('estado')).toBe('DESCONECTADO'));
  expect(leaveCall).toHaveBeenCalledWith(2);
});

it('si lo sacan de la sala no vuelve a entrar', async () => {
  await entrar();
  await emitir({ ...vacio, razon: 'PARTICIPANT_REMOVED' });
  expect(texto('estado')).toBe('ERROR');
  expect(joinCall).toHaveBeenCalledTimes(1);
});

it('ante un corte pide un token nuevo', async () => {
  await entrar();
  await emitir({ ...vacio, razon: 'SIGNAL_CLOSE' });
  await waitFor(() => expect(joinCall).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(texto('estado')).toBe('CONECTADO'));
});

it('muestra el error de la app y libera el ingreso', async () => {
  invoke.mockImplementation(async (comando) => { if (comando === 'voz_entrar') throw 'Sin servidor'; return vacio; });
  render(<CallProvider><Panel /></CallProvider>);
  tocar('Unirse');
  await waitFor(() => expect(texto('error')).toBe('Sin servidor'));
  expect(leaveCall).toHaveBeenCalledWith(2);
});

it('la tecla para hablar se activa después de elegirla', async () => {
  const ajustes = { modoTecla: false, tecla: null, entrada: null, salida: null };
  invoke.mockImplementation(async (comando, datos) => {
    if (comando === 'voz_dispositivos') return { entradas: [{ id: 'usb', nombre: 'Micrófono USB' }], salidas: [] };
    if (comando === 'voz_capturar_tecla') return { ...ajustes, tecla: 'Mouse4' };
    if (comando === 'voz_modo_tecla') return { ...ajustes, tecla: 'Mouse4', modoTecla: datos.activo };
    return ajustes;
  });
  render(<NativeVoiceSettings />);
  expect(await screen.findByRole('switch', { name: /Tecla para hablar/ })).toBeDisabled();
  expect(await screen.findByRole('option', { name: 'Micrófono USB' })).toBeInTheDocument();
  tocar('Elegir tecla');
  await screen.findByText('Botón 4 del mouse');
  fireEvent.click(screen.getByRole('switch', { name: /Tecla para hablar/ }));
  await waitFor(() => expect(screen.getByRole('switch', { name: /Tecla para hablar/ })).toHaveAttribute('aria-checked', 'true'));
  expect(comandos()).toContain('voz_modo_tecla');
});

it('la supresión de ruido se apaga y se prende', async () => {
  let supresion = true;
  invoke.mockImplementation(async (comando, datos) => {
    if (comando === 'voz_dispositivos') return { entradas: [], salidas: [] };
    if (comando === 'voz_supresion') supresion = datos.activa;
    return { modoTecla: false, tecla: null, entrada: null, salida: null, supresion };
  });
  render(<NativeVoiceSettings />);
  const interruptor = await screen.findByRole('switch', { name: 'Supresión de ruido' });
  expect(interruptor).toHaveAttribute('aria-checked', 'true');
  fireEvent.click(interruptor);
  await waitFor(() => expect(interruptor).toHaveAttribute('aria-checked', 'false'));
  expect(invoke).toHaveBeenCalledWith('voz_supresion', { activa: false });
});

it('la prueba de micrófono muestra el nivel y termina sola', async () => {
  render(<MicrophoneTest onError={vi.fn()} />);
  tocar('Probar micrófono');
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('voz_probar_microfono', { activa: true }));
  await emitir(0.5);
  expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow', '50');
  await emitir(null);
  expect(screen.getByRole('button', { name: 'Probar micrófono' })).toBeInTheDocument();
  expect(invoke).toHaveBeenCalledWith('voz_probar_microfono', { activa: false });
});

it('si el micrófono falla avisa y corta la prueba', async () => {
  const onError = vi.fn();
  invoke.mockRejectedValue('No se pudo usar el micrófono.');
  render(<MicrophoneTest onError={onError} />);
  tocar('Probar micrófono');
  await waitFor(() => expect(onError).toHaveBeenCalledWith(expect.objectContaining({ message: 'No se pudo usar el micrófono.' })));
  expect(screen.getByRole('button', { name: 'Probar micrófono' })).toBeInTheDocument();
});
