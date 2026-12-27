export const enApp = () => Boolean(window.__TAURI__?.core);

async function invocar(comando, datos) {
  try {
    return await window.__TAURI__.core.invoke(comando, datos);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : 'La app no pudo completar la acción.');
  }
}

export const entrarVoz = (datos) => invocar('voz_entrar', datos);
export const salirVoz = () => invocar('voz_salir');
export const microfonoVoz = (activo) => invocar('voz_microfono', { activo });
export const estadoVoz = () => invocar('voz_estado');
export const ajustesVoz = () => invocar('voz_ajustes');
export const dispositivosVoz = () => invocar('voz_dispositivos');
export const elegirDispositivoVoz = (tipo, id) => invocar('voz_elegir_dispositivo', { tipo, id });
export const modoTecla = (activo) => invocar('voz_modo_tecla', { activo });
export const capturarTecla = () => invocar('voz_capturar_tecla');
export const retenerVentana = (activa) => invocar('ventana_retener', { activa });

export function escucharVoz(alCambiar) {
  const escucha = window.__TAURI__.event.listen('voz:estado', ({ payload }) => alCambiar(payload));
  return () => { escucha.then((dejar) => dejar()).catch(() => {}); };
}
