import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { afterAll, beforeEach, expect, test, vi } from 'vitest';
import RegisterPage from '../pages/RegisterPage.jsx';

const mock = vi.hoisted(() => {
  vi.stubEnv('VITE_REGISTRO_CON_CODIGO', 'true');
  return { post: vi.fn(), crearCuenta: vi.fn() };
});
vi.mock('../hooks/useAuth.js', () => ({ useAuth: () => ({ crearCuenta: mock.crearCuenta, entrar: vi.fn() }) }));
vi.mock('../services/api.js', () => ({ api: { post: mock.post, patch: vi.fn().mockResolvedValue({}) } }));

beforeEach(() => {
  mock.post.mockReset().mockResolvedValue({ disponible: true });
  mock.crearCuenta.mockReset();
});
afterAll(() => vi.unstubAllEnvs());

const escribir = (etiqueta, value) => fireEvent.change(screen.getByLabelText(etiqueta), { target: { value } });

function mostrar() {
  render(<MemoryRouter><RegisterPage /></MemoryRouter>);
  escribir('Correo', 'ana@example.test');
  escribir('Contraseña', 'Clave12345');
  escribir('Confirmar contraseña', 'Clave12345');
}

test('sin código no avanza', async () => {
  mostrar();
  fireEvent.click(screen.getByText('Siguiente'));
  await screen.findByText('Ingresá el código.');
  expect(mock.post).not.toHaveBeenCalled();
});

test('un código inválido vuelve al primer paso', async () => {
  mock.crearCuenta.mockRejectedValue({ code: 'INVALID_REGISTRATION_CODE' });
  mostrar();
  escribir('Código de registro', ' abc ');
  fireEvent.click(screen.getByText('Siguiente'));
  await screen.findByLabelText('Nombre visible');
  escribir('Nombre visible', 'Ana');
  fireEvent.click(screen.getByText('Siguiente'));
  await screen.findByText('Disponible');
  fireEvent.click(screen.getByText('Siguiente'));
  fireEvent.click(await screen.findByText('Omitir'));
  await screen.findByRole('heading', { name: 'Sumá una foto' });
  fireEvent.click(screen.getByText('Crear cuenta'));
  await screen.findByText('El código no es válido.');
  expect(mock.crearCuenta).toHaveBeenCalledWith(expect.objectContaining({ codigoRegistro: 'abc' }));
});
