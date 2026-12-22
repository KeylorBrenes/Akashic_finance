import { createServer, request as solicitar } from 'node:http';
import { once } from 'node:events';
import { expect } from '@playwright/test';
import { version } from './support/api';
import { test } from './support/fixture';

test(
  'AC-01 Al abrir Inicio y Cuentas el cliente reutiliza conexiones con el servicio',
  { tag: ['@BUG-005', '@BUG-005-AC-01'] },
  async ({ servicio, request }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    const actual = await version(request, servicio.url);
    let conexiones = 0;
    const rutas: string[] = [];
    const proxy = createServer((entrada, salida) => {
      rutas.push(entrada.url ?? '');
      const destino = solicitar(
        new URL(entrada.url ?? '/', servicio.url),
        {
          method: entrada.method,
          headers: { ...entrada.headers, host: new URL(servicio.url).host },
        },
        (respuesta) => {
          const headers = { ...respuesta.headers };
          delete headers.connection;
          salida.writeHead(respuesta.statusCode ?? 502, headers);
          respuesta.pipe(salida);
        },
      );
      destino.on('error', () => salida.destroy());
      entrada.pipe(destino);
    });
    proxy.on('connection', () => conexiones++);
    proxy.listen(0, '127.0.0.1');
    await once(proxy, 'listening');
    const direccion = proxy.address();
    if (!direccion || typeof direccion === 'string')
      throw new Error('Puerto del intermediario no disponible');
    try {
      const paso = await servicio.abrirCliente(
        servicio.token,
        `http://127.0.0.1:${direccion.port}`,
      );
      await paso(`expect "Conectado a la API · versión ${actual}"`);
      await paso('goto cuentas');
      await paso('expect "Todavía no hay entidades."');
      expect(rutas).toEqual(
        expect.arrayContaining(['/api/health', '/api/session', '/api/entities']),
      );
      expect(conexiones).toBeLessThan(rutas.length);
    } finally {
      proxy.closeAllConnections();
      await new Promise<void>((resolve) => proxy.close(() => resolve()));
    }
  },
);
