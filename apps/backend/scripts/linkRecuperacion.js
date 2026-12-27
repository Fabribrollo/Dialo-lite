import { prisma } from '../src/prisma/client.js';
import { createResetLink } from '../src/services/authService.js';

const nombreUsuario = process.argv[2];
const usuario = nombreUsuario && await prisma.usuario.findUnique({ where: { nombreUsuario }, select: { id: true } });

if (usuario) console.log(await createResetLink(usuario.id));
else {
  console.error(nombreUsuario ? 'Ese usuario no existe' : 'Uso: node scripts/linkRecuperacion.js nombre_de_usuario');
  process.exitCode = 1;
}
await prisma.$disconnect();
