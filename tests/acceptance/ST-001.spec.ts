import { expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { test } from './support/fixture';

for (const recorrido of [
  { titulo: 'dos pulsaciones de Tab', teclas: ['tab', 'tab'] },
  { titulo: 'Mayús+Tab', teclas: ['shift-tab'] },
]) {
  test(
    `BUG-010 Me muevo de Inicio a Cuentas con ${recorrido.titulo}`,
    { tag: ['@ST-001', '@BUG-010'] },
    async ({ servicio }) => {
      const paso = await servicio.abrirCliente();
      await paso(`expect "No pude conectar con la API en ${servicio.url}"`);
      await paso('expect Reintentar');
      for (const tecla of recorrido.teclas) await paso(`press ${tecla}`);
      await paso('press enter');
      await paso('expect "Cuentas y entidades"');
      await paso(`absent "No pude conectar con la API en ${servicio.url}"`);
    },
  );
}

test(
  'BUG-010 Vuelvo a Reintentar con tres pulsaciones de Tab y conecto con Enter',
  { tag: ['@ST-001', '@BUG-010'] },
  async ({ servicio }) => {
    const paso = await servicio.abrirCliente();
    await paso('expect Reintentar');
    await paso('press tab');
    await paso('press tab');
    await paso('press tab');
    await servicio.crearBase();
    await servicio.iniciar();
    await paso('press enter');
    await paso('expect "Conectado a la API"');
  },
);

test(
  'BUG-010 Registro una entidad con su remitente al pasar a Guardar con Tab',
  { tag: ['@ST-001', '@BUG-010'] },
  async ({ servicio }) => {
    await servicio.crearBase();
    await servicio.iniciar();
    const marca = randomUUID();
    const nombre = `Banco ${marca}`;
    const remitente = `avisos-${marca}@banco.example`;
    const paso = await servicio.abrirCliente();
    await paso('goto cuentas');
    await paso('click agregar-entidad');
    await paso('expect "Nueva entidad"');
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    await paso('press tab');
    await paso('press enter');
    await paso(`expect "${nombre}"`);
    await paso(`expect "${remitente}"`);
    await paso('absent Cancelar');
  },
);

for (const ancho of [360, 760]) {
  test(
    `BUG-006 Veo Cuentas y abro el alta con ${ancho} px`,
    { tag: ['@ST-001', '@BUG-006'] },
    async ({ servicio }) => {
      await servicio.crearBase();
      await servicio.iniciar();
      const paso = await servicio.abrirCliente(undefined, undefined, ancho);
      await paso('goto cuentas');
      await paso('expect "Todavía no hay entidades."');
      await paso('absent AKASHIC');
      await paso('click agregar-entidad');
      await paso('expect "Nueva entidad"');
      if (ancho === 760) {
        const anchoMayor = await servicio.abrirCliente(undefined, undefined, 761);
        await anchoMayor('goto cuentas');
        await anchoMayor('expect "Todavía no hay entidades."');
        await anchoMayor('expect AKASHIC');
      }
    },
  );
}

for (const caso of [
  { titulo: 'nombre vacío', name: '', senders: ['a@example.com'], field: 'name' },
  { titulo: 'nombre con espacios', name: '   ', senders: ['a@example.com'], field: 'name' },
  { titulo: 'nombre con NUL', name: 'a\0b', senders: ['a@example.com'], field: 'name' },
  { titulo: 'ambos campos inválidos', name: '', senders: [], field: 'name' },
  { titulo: 'sin remitentes', name: 'Banco', senders: [], field: 'senders' },
  { titulo: 'remitente vacío', name: 'Banco', senders: [' '], field: 'senders' },
  { titulo: 'dirección inválida', name: 'Banco', senders: ['invalida'], field: 'senders' },
  {
    titulo: 'remitente repetido',
    name: 'Banco',
    senders: ['a@example.com', 'a@example.com'],
    field: 'senders',
  },
]) {
  test(
    `BUG-007 La API indica qué corregir al registrar una entidad (${caso.titulo})`,
    { tag: ['@ST-001', '@BUG-007'] },
    async ({ servicio, request }) => {
      await servicio.crearBase();
      await servicio.iniciar();
      const url = servicio.url + '/api/entities';
      const headers = { Authorization: 'Bearer ' + servicio.token };
      if (caso.titulo === 'remitente repetido') {
        const senders = [`avisos-${randomUUID()}@banco.example`];
        const alta = await request.post(url, { headers, data: { name: 'Primera', senders } });
        expect(alta.status()).toBe(201);
        const conflicto = await request.post(url, { headers, data: { name: 'Segunda', senders } });
        expect(conflicto.status()).toBe(409);
        const problema = await conflicto.json();
        expect(problema).toMatchObject({
          status: 409,
          type: expect.stringMatching(/\/sender-conflict$/),
          detail: expect.stringContaining(senders[0]),
        });
        expect(problema).not.toHaveProperty('field');
      }
      const respuesta = await request.post(url, {
        headers,
        maxRedirects: 0,
        data: { name: caso.name, senders: caso.senders },
      });
      expect(respuesta.status()).toBe(422);
      expect(respuesta.headers()['content-type']).toContain('application/problem+json');
      expect(await respuesta.json()).toMatchObject({
        status: 422,
        type: expect.stringMatching(/\/invalid-entity$/),
        title: expect.stringMatching(/\S/),
        detail: expect.stringMatching(/\S/),
        field: caso.field,
      });
    },
  );
}

for (const control of ['nav-inicio', 'Inicio']) {
  test(
    `BUG-008 Vuelvo de Cuentas a Inicio por ${control}`,
    { tag: ['@ST-001', '@BUG-008'] },
    async ({ servicio }) => {
      await servicio.crearBase();
      await servicio.iniciar();
      const paso = await servicio.abrirCliente();
      await paso('goto cuentas');
      await paso('expect "Todavía no hay entidades."');
      await paso(`click ${control}`);
      await paso('expect "Conectado a la API"');
    },
  );
}
