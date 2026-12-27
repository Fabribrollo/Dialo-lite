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
export const supresionVoz = (activa) => invocar('voz_supresion', { activa });
export const probarMicrofono = (activa) => invocar('voz_probar_microfono', { activa });
export const modoTecla = (activo) => invocar('voz_modo_tecla', { activo });
export const capturarTecla = () => invocar('voz_capturar_tecla');
export const retenerVentana = (activa) => invocar('ventana_retener', { activa });

function escuchar(evento, alRecibir) {
  const escucha = window.__TAURI__.event.listen(evento, ({ payload }) => alRecibir(payload));
  return () => { escucha.then((dejar) => dejar()).catch(() => {}); };
}

export const escucharVoz = (alCambiar) => escuchar('voz:estado', alCambiar);
export const escucharNivel = (alMedir) => escuchar('voz:nivel', alMedir);
