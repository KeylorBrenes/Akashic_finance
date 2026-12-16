import { expect } from '@playwright/test';
import { consultar, version } from './support/api';
import { test } from './support/fixture';

test(
  'AC-01 El servicio responde que está vivo e indica su versión sin token (US-001 AC-04)',
  { tag: ['@EN-001', '@EN-001-AC-01'] },
  async ({ servicio, request }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    await version(request, servicio.url);
  },
);

test(
  'AC-02 El servicio está listo con la base al día sin pedir token (US-001 AC-04)',
  { tag: ['@EN-001', '@EN-001-AC-02'] },
  async ({ servicio, request }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    expect(await consultar(request, servicio.url + '/api/ready')).toEqual({ status: 'ready' });
  },
);

test(
  'AC-03 El servicio sigue vivo sin base y queda listo en la primera consulta al recuperarla',
  { tag: ['@EN-001', '@EN-001-AC-03'] },
  async ({ servicio, request }) => {
    await servicio.iniciar();
    await version(request, servicio.url);
    const ready = servicio.url + '/api/ready';
    expect(await consultar(request, ready, 503)).toMatchObject({
      type: 'https://akashic.local/problems/database-unavailable',
      title: 'Base de datos no disponible',
      status: 503,
      detail: 'El servicio no puede conectar con su base de datos.',
    });
    await servicio.crearBase();
    expect(await consultar(request, ready)).toEqual({ status: 'ready' });
  },
);

test(
  'AC-04 La descripción de la API incluye las consultas de vivo y listo',
  { tag: ['@EN-001', '@EN-001-AC-04'] },
  async ({ servicio, request }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    const api = await consultar(request, servicio.url + '/api/openapi.json', 200, servicio.token);
    expect(api.openapi).toMatch(/^3\.1\.\d+$/);
    for (const ruta of ['/api/health', '/api/ready']) {
      expect(api.paths[ruta].get).toEqual(expect.any(Object));
    }
  },
);

test(
  'AC-05 Al abrir el cliente con mi token veo el título y la versión del servicio (US-001 AC-06)',
  { tag: ['@EN-001', '@EN-001-AC-05'] },
  async ({ servicio, request }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    const actual = await version(request, servicio.url);
    const paso = await servicio.abrirCliente();
    await paso('expect "Akashic · Finanzas"');
    await paso(`expect "Conectado a la API · versión ${actual}"`);
    await paso('absent Reintentar');
  },
);

test(
  'AC-06 Al abrir el cliente sin API veo la dirección y puedo reintentar cuando vuelve',
  { tag: ['@EN-001', '@EN-001-AC-06'] },
  async ({ servicio, request }) => {
    const paso = await servicio.abrirCliente();
    await paso(`expect "No pude conectar con la API en ${servicio.url}"`);
    await paso('expect Reintentar');
    await servicio.crearBase();
    await servicio.iniciar();
    const actual = await version(request, servicio.url);
    await paso('click Reintentar');
    await paso(`expect "Conectado a la API · versión ${actual}"`);
    await paso('absent Reintentar');
  },
);
