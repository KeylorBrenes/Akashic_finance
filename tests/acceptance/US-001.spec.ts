import { expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { consultar, version } from './support/api';
import { test } from './support/fixture';

for (const [id, caso] of [
  ['AC-01', 'sin token'],
  ['AC-02', 'con un token equivocado'],
] as const) {
  test(
    `${id} El servicio rechaza y registra la consulta del contrato de la API ${caso}`,
    { tag: ['@US-001', '@US-001-' + id] },
    async ({ servicio, request }) => {
      await servicio.crearBase();
      await servicio.iniciar();
      const ruta = '/api/openapi.json';
      const enviado = randomUUID().replaceAll('-', '');
      const respuesta = await request.get(servicio.url + ruta, {
        headers: id === 'AC-01' ? {} : { Authorization: 'Bearer ' + enviado },
        maxRedirects: 0,
      });
      expect(respuesta.status(), 'El contrato requiere autorización (401)').toBe(401);
      expect(respuesta.headers()['content-type'].split(';')[0]).toBe('application/problem+json');
      expect(respuesta.headers()['www-authenticate']).toBe('Bearer');
      expect(await respuesta.json()).toEqual({
        type: 'https://akashic.local/problems/unauthorized',
        title: 'No autorizado',
        status: 401,
        detail: 'Falta el token o no es válido.',
      });
      await expect
        .poll(() =>
          servicio.registro.some(
            (linea) => linea.includes('token rechazado') && linea.includes(ruta),
          ),
        )
        .toBe(true);
      expect(servicio.registro.join('\n')).not.toContain(enviado);
      expect(servicio.registro.join('\n')).not.toContain(servicio.token);
    },
  );
}

test(
  'AC-03 Con mi token de 32 caracteres consulto el contrato y confirmo que pertenece al escritorio',
  { tag: ['@US-001', '@US-001-AC-03'] },
  async ({ servicio, request }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    const api = await consultar(request, servicio.url + '/api/openapi.json', 200, servicio.token);
    expect(api.openapi).toMatch(/^3\.1\.\d+$/);
    const sesion = await consultar(request, servicio.url + '/api/session', 200, servicio.token);
    expect(sesion).toEqual({ consumer: 'escritorio' });
    expect(
      api.paths['/api/session'].get.responses['200'].content['application/json'].schema,
    ).toBeDefined();
    expect(Object.values(api.components.securitySchemes)).toContainEqual(
      expect.objectContaining({ type: 'http', scheme: 'bearer' }),
    );
  },
);

for (const [caso, valor, mensaje] of [
  ['sin token', undefined, 'Falta la variable FINANZAS_DESKTOP_TOKEN'],
  [
    'con 31 caracteres',
    randomUUID().replaceAll('-', '').slice(1),
    'FINANZAS_DESKTOP_TOKEN debe tener al menos 32 caracteres',
  ],
] as const) {
  test(
    `AC-05 El servicio no arranca ${caso} y explica el motivo en el registro`,
    { tag: ['@US-001', '@US-001-AC-05'] },
    async ({ servicio }) => {
      await servicio.crearBase();
      await servicio.probarArranque(valor);
      const salida = servicio.registro.join('\n');
      expect(salida).toContain(mensaje);
      if (valor) expect(salida).not.toContain(valor);
    },
  );
}

for (const [id, caso, valor] of [
  ['AC-07', 'sin token guardado', null],
  ['AC-07', 'con el archivo de token vacío', ''],
  ['AC-08', 'con un token rechazado', randomUUID().replaceAll('-', '')],
] as const) {
  test(
    `${id} Al abrir el cliente ${caso} veo el motivo y puedo reintentar tras guardarlo`,
    { tag: ['@US-001', '@US-001-' + id] },
    async ({ servicio, request }) => {
      await servicio.crearBase();
      await servicio.iniciar();
      const actual = await version(request, servicio.url);
      const paso = await servicio.abrirCliente(valor);
      const mensaje =
        id === 'AC-07'
          ? 'Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token'
          : 'La API rechazó el token de este cliente';
      await paso(`expect "${mensaje}"`);
      await paso('expect Reintentar');
      await servicio.guardarToken(servicio.token);
      await paso('click Reintentar');
      await paso(`expect "Conectado a la API · versión ${actual}"`);
      await paso('absent Reintentar');
    },
  );
}
