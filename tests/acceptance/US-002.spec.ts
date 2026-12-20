import { expect, type APIRequestContext } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { consultar } from './support/api';
import { fallarEscrituras } from './support/database';
import { test, type Servicio } from './support/fixture';

type Entidad = { id: string; name: string; senders: string[] };

const marca = () => randomUUID().replaceAll('-', '').slice(0, 10);
const normalizada = (direccion: string) => direccion.trim().toLowerCase();
const etiquetas = (criterio: string) => ({ tag: ['@US-002', '@US-002-' + criterio] });

// Neither the order of the entities nor that of their senders is part of the contract.
// Names may repeat, so the senders break the tie.
const sinOrden = (lista: Entidad[]) =>
  lista
    .map((entidad) => ({ ...entidad, senders: [...entidad.senders].sort() }))
    .sort(
      (a, b) => a.name.localeCompare(b.name) || a.senders.join().localeCompare(b.senders.join()),
    );
// The id is whatever the service gives: any string matches.
const entidad = (name: string, senders: string[]): Entidad => ({
  id: expect.any(String) as unknown as string,
  name,
  senders,
});

async function iniciar(servicio: Servicio) {
  await servicio.crearBase();
  await servicio.iniciar();
}

function alta(
  request: APIRequestContext,
  servicio: Servicio,
  data: { name: string; senders: string[] },
  headers: Record<string, string> = { Authorization: 'Bearer ' + servicio.token },
) {
  return request.post(servicio.url + '/api/entities', { data, headers, maxRedirects: 0 });
}

async function registrar(
  request: APIRequestContext,
  servicio: Servicio,
  name: string,
  senders: string[],
): Promise<Entidad> {
  const respuesta = await alta(request, servicio, { name, senders });
  expect(respuesta.status(), 'alta de ' + name).toBe(201);
  return respuesta.json();
}

async function listar(request: APIRequestContext, servicio: Servicio) {
  const url = servicio.url + '/api/entities';
  return sinOrden(await consultar(request, url, 200, servicio.token));
}

async function abrirFormulario(servicio: Servicio) {
  const paso = await servicio.abrirCliente();
  await paso('goto cuentas');
  await paso('click agregar-entidad');
  return paso;
}

test(
  'AC-01 Agrego una entidad en «Cuentas y entidades», aparece sin cuentas y sigue al volver a abrir el cliente',
  etiquetas('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Banco Alta ' + m;
    const escrita = `  Avisos-${m}@Banco.Example  `;
    const paso = await abrirFormulario(servicio);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${escrita}"`);
    await paso('click guardar-entidad');
    // The normalized address only exists in the saved entity, not in what was typed.
    await paso(`expect "${normalizada(escrita)}"`);
    await paso(`expect "${nombre}"`);
    await paso('expect "Agregar entidad"');
    await paso('absent Cancelar');
    expect(await listar(request, servicio)).toEqual([entidad(nombre, [normalizada(escrita)])]);

    const reabierto = await servicio.abrirCliente();
    await reabierto('goto cuentas');
    await reabierto(`expect "${nombre}"`);
    await reabierto(`expect "${normalizada(escrita)}"`);
  },
);

test(
  'AC-01 En «Cuentas y entidades» veo una entidad sin cuentas con todos sus remitentes',
  etiquetas('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Banco Varios ' + m;
    const remitentes = [`avisos-${m}@banco.example`, `cobros-${m}@banco.example`];
    await registrar(request, servicio, nombre, remitentes);
    const paso = await servicio.abrirCliente();
    await paso('goto cuentas');
    await paso(`expect "${nombre}"`);
    for (const remitente of remitentes) await paso(`expect "${remitente}"`);
    await paso('expect "Agregar entidad"');
  },
);

test(
  'AC-01 Agrego una entidad con el mismo nombre que otra y veo las dos con sus remitentes',
  etiquetas('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Banco Homonimo ' + m;
    const anterior = `avisos-${m}@banco.example`;
    const nuevo = `cobros-${m}@banco.example`;
    await registrar(request, servicio, nombre, [anterior]);
    const paso = await abrirFormulario(servicio);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${nuevo}"`);
    await paso('click guardar-entidad');
    await paso(`expect "${nuevo}"`);
    await paso(`expect "${anterior}"`);
    await paso('absent Cancelar');
    const guardadas = await listar(request, servicio);
    expect(guardadas).toEqual(sinOrden([entidad(nombre, [anterior]), entidad(nombre, [nuevo])]));
    expect(new Set(guardadas.map(({ id }) => id)).size).toBe(2);
  },
);

for (const caso of [
  {
    titulo: 'con el nombre vacío',
    campo: 'entidad-nombre',
    mensaje: () => 'Escribí el nombre de la entidad.',
    invalido: () => null,
  },
  {
    titulo: 'sin remitentes',
    campo: 'entidad-remitentes',
    mensaje: () => 'Agregá al menos un remitente.',
    invalido: () => '   ',
  },
  {
    titulo: 'con una dirección inválida',
    campo: 'entidad-remitentes',
    mensaje: (m: string) => `Revisá esta dirección: sin-arroba-${m}`,
    invalido: (m: string) => `sin-arroba-${m}`,
  },
]) {
  test(
    `AC-02 Al guardar ${caso.titulo} veo qué corregir, conservo lo escrito y no se crea la entidad`,
    etiquetas('AC-02'),
    async ({ servicio, request }) => {
      await iniciar(servicio);
      const m = marca();
      const nombre = 'Banco Corregido ' + m;
      const remitente = `avisos-${m}@banco.example`;
      const correctos: Record<string, string> = {
        'entidad-nombre': nombre,
        'entidad-remitentes': remitente,
      };
      const paso = await abrirFormulario(servicio);
      for (const [campo, valor] of Object.entries(correctos)) {
        const escrito = campo === caso.campo ? caso.invalido(m) : valor;
        if (escrito !== null) await paso(`fill ${campo} "${escrito}"`);
      }
      await paso('click guardar-entidad');
      await paso(`expect "${caso.mensaje(m)}"`);
      expect(await listar(request, servicio)).toEqual([]);

      // Only the wrong field is typed again: the other one must still be in the form.
      await paso(`fill ${caso.campo} "${correctos[caso.campo]}"`);
      await paso('click guardar-entidad');
      await expect.poll(() => listar(request, servicio)).toEqual([entidad(nombre, [remitente])]);
    },
  );
}

test(
  'AC-02 La API rechaza un nombre vacío, una lista sin remitentes o una dirección inválida sin crear nada',
  etiquetas('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const name = 'Banco Invalido ' + m;
    const ok = `avisos-${m}@banco.example`;
    const invalidos: [string, { name: string; senders: string[] }][] = [
      ['nombre vacío', { name: '', senders: [ok] }],
      ['nombre de solo espacios', { name: '   ', senders: [ok] }],
      ['sin remitentes', { name, senders: [] }],
      ['remitente vacío', { name, senders: ['   '] }],
      ['sin arroba', { name, senders: ['sin-arroba'] }],
      ['sin buzón', { name, senders: ['@banco.example'] }],
      ['sin dominio', { name, senders: ['avisos@'] }],
      ['con nombre descriptivo', { name, senders: [`Banco <${ok}>`] }],
      ['con espacio interno', { name, senders: [`avi sos-${m}@banco.example`] }],
      ['lista en una dirección', { name, senders: [`${ok}, otro-${m}@banco.example`] }],
      ['no ASCII', { name, senders: [`avisós-${m}@banco.example`] }],
      ['una válida y una inválida', { name, senders: [ok, 'sin-arroba'] }],
      ['repetida en la solicitud', { name, senders: [ok, `  ${ok.toUpperCase()} `] }],
    ];
    for (const [caso, datos] of invalidos) {
      const respuesta = await alta(request, servicio, datos);
      expect(respuesta.status(), caso).toBe(422);
      expect(respuesta.headers()['content-type'].split(';')[0], caso).toBe(
        'application/problem+json',
      );
      const problema = await respuesta.json();
      expect(problema, caso).toMatchObject({
        type: expect.stringMatching(/\/invalid-entity$/),
        status: 422,
        detail: expect.stringMatching(/\S/),
      });
      // A repeated sender must be pointed out; how it is written in the message is free.
      if (caso === 'repetida en la solicitud') {
        expect(problema.detail.toLowerCase(), caso).toContain(ok);
      }
    }
    expect(await listar(request, servicio)).toEqual([]);
    await registrar(request, servicio, name, [ok]);
  },
);

test(
  'AC-03 La API rechaza el alta completa si un remitente ya es de otra entidad, aun con otras mayúsculas o espacios',
  etiquetas('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const primera = 'Banco Primero ' + m;
    const segunda = 'Banco Segundo ' + m;
    const escrita = `  Avisos-${m}@Banco.Example  `;
    const ocupada = normalizada(escrita);
    const libres = [`a-libre-${m}@banco.example`, `z-libre-${m}@banco.example`];
    await registrar(request, servicio, primera, [escrita]);

    for (const variante of [ocupada, ocupada.toUpperCase(), `  ${ocupada}  `, escrita]) {
      const respuesta = await alta(request, servicio, {
        name: segunda,
        senders: [libres[0], variante, libres[1]],
      });
      expect(respuesta.status(), `«${variante}»`).toBe(409);
      expect(respuesta.headers()['content-type'].split(';')[0]).toBe('application/problem+json');
      expect(await respuesta.json()).toMatchObject({
        type: expect.stringMatching(/\/sender-conflict$/),
        status: 409,
        detail: expect.stringContaining(ocupada),
      });
    }
    expect(await listar(request, servicio)).toEqual([entidad(primera, [ocupada])]);

    // The valid senders of the rejected request were not kept: they can be registered now.
    await registrar(request, servicio, segunda, libres);
    expect(await listar(request, servicio)).toEqual(
      sinOrden([entidad(primera, [ocupada]), entidad(segunda, libres)]),
    );
  },
);

test(
  'AC-03 Con altas simultáneas del mismo remitente solo una entidad lo conserva y las demás no quedan a medias',
  etiquetas('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const comun = `comun-${m}@banco.example`;
    const intentos = Array.from({ length: 8 }, (_, i) => ({
      name: `Banco Simultaneo ${i} ${m}`,
      senders: [`propia-${i}-${m}@banco.example`, i % 2 ? comun.toUpperCase() : comun],
    }));
    const estados = await Promise.all(
      intentos.map(async (datos) => (await alta(request, servicio, datos)).status()),
    );
    expect([...estados].sort()).toEqual([201, 409, 409, 409, 409, 409, 409, 409]);
    const ganadora = intentos[estados.indexOf(201)];
    const guardada = entidad(ganadora.name, ganadora.senders.map(normalizada).sort());
    expect(await listar(request, servicio)).toEqual([guardada]);

    const libres = intentos.filter((datos) => datos !== ganadora).map((datos) => datos.senders[0]);
    await registrar(request, servicio, 'Banco Posterior ' + m, libres);
  },
);

test(
  'AC-03 En el formulario veo el remitente en conflicto, corrijo y guardo sin volver a empezar',
  etiquetas('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const primera = 'Banco Dueño ' + m;
    const segunda = 'Banco Choque ' + m;
    const ocupada = `avisos-${m}@banco.example`;
    const libre = `otro-${m}@banco.example`;
    await registrar(request, servicio, primera, [ocupada]);
    const paso = await abrirFormulario(servicio);
    await paso(`fill entidad-nombre "${segunda}"`);
    await paso(`fill entidad-remitentes "  ${ocupada.toUpperCase()}  "`);
    await paso('click guardar-entidad');
    await paso(`expect "La dirección ${ocupada} ya pertenece a otra entidad."`);
    expect(await listar(request, servicio)).toEqual([entidad(primera, [ocupada])]);

    // The name is not typed again: the same form must have kept it.
    await paso(`fill entidad-remitentes "${libre}"`);
    await paso('click guardar-entidad');
    await expect
      .poll(() => listar(request, servicio))
      .toEqual(sinOrden([entidad(primera, [ocupada]), entidad(segunda, [libre])]));
    // The other entity's name is only in the list: what was typed cannot satisfy it.
    await paso(`expect "${primera}"`);
    await paso(`expect "${libre}"`);
    await paso('absent Cancelar');
  },
);

test(
  'AC-04 Si la escritura falla a medias, la API muestra un error genérico y no queda un registro parcial',
  etiquetas('AC-04'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const previa = 'Banco Previo ' + m;
    const anterior = `previo-${m}@banco.example`;
    await registrar(request, servicio, previa, [anterior]);
    const falla = 'z-falla-' + m;
    const datos = {
      name: 'Banco Parcial ' + m,
      senders: [`a-valida-${m}@banco.example`, `${falla}@banco.example`],
    };
    const reparar = await fallarEscrituras(servicio.base, falla);

    const respuesta = await alta(request, servicio, datos);
    expect(respuesta.status()).toBe(503);
    expect(respuesta.headers()['content-type'].split(';')[0]).toBe('application/problem+json');
    const cuerpo = await respuesta.text();
    expect(JSON.parse(cuerpo)).toMatchObject({ status: 503 });
    expect(cuerpo).not.toContain('fallo provocado');
    expect(cuerpo).not.toContain(falla);
    expect(await listar(request, servicio)).toEqual([entidad(previa, [anterior])]);

    await reparar();
    await registrar(request, servicio, datos.name, datos.senders);
  },
);

test(
  'AC-04 Si el servicio no puede completar el alta veo el error, conservo los datos y reintento',
  etiquetas('AC-04'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const previa = 'Banco Previo ' + m;
    const anterior = `previo-${m}@banco.example`;
    await registrar(request, servicio, previa, [anterior]);
    const nombre = 'Banco Reintento ' + m;
    const remitente = `z-falla-${m}@banco.example`;
    const paso = await abrirFormulario(servicio);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    const reparar = await fallarEscrituras(servicio.base, 'z-falla-' + m);
    await paso('click guardar-entidad');
    await paso('expect "No pude guardar la entidad. Intentá de nuevo."');
    await paso('expect Cancelar');
    expect(await listar(request, servicio)).toEqual([entidad(previa, [anterior])]);

    await reparar();
    // Nothing is typed again: the retry sends what the form kept.
    await paso('click guardar-entidad');
    await expect
      .poll(() => listar(request, servicio))
      .toEqual(sinOrden([entidad(previa, [anterior]), entidad(nombre, [remitente])]));
    // The previous entity's name is only in the list: what was typed cannot satisfy it.
    await paso(`expect "${previa}"`);
    await paso(`expect "${nombre}"`);
    await paso('absent Cancelar');
  },
);

test(
  'AC-05 Con un token válido registro una entidad por la API y la recupero con sus remitentes',
  etiquetas('AC-05'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    expect(await listar(request, servicio)).toEqual([]);
    const m = marca();
    const nombre = 'Banco de la API ' + m;
    const escritas = [`  Avisos+Alertas.${m}@Mail.Banco.Example  `, `COBROS-${m}@BANCO.EXAMPLE`];
    const creada = await registrar(request, servicio, `  ${nombre}  `, escritas);
    expect(sinOrden([creada])).toEqual([entidad(nombre, escritas.map(normalizada).sort())]);
    expect(creada.id).not.toBe('');
    const otra = await registrar(request, servicio, 'Otro ' + m, [`otro-${m}@banco.example`]);
    expect(otra.id).not.toBe(creada.id);
    const esperadas = sinOrden([creada, otra]);
    expect(await listar(request, servicio)).toEqual(esperadas);
    expect(await listar(request, servicio), 'los id son estables').toEqual(esperadas);
  },
);

test(
  'AC-05 Sin token o con uno incorrecto la API rechaza consultar y registrar entidades',
  etiquetas('AC-05'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Banco Protegido ' + m;
    const remitente = `avisos-${m}@banco.example`;
    await registrar(request, servicio, nombre, [remitente]);
    const ajenos: Record<string, string>[] = [
      {},
      { Authorization: 'Bearer ' + randomUUID().replaceAll('-', '') },
    ];
    for (const headers of ajenos) {
      const consulta = await request.get(servicio.url + '/api/entities', {
        headers,
        maxRedirects: 0,
      });
      const registro = await alta(
        request,
        servicio,
        { name: 'Intruso ' + m, senders: [`intruso-${m}@banco.example`] },
        headers,
      );
      for (const respuesta of [consulta, registro]) {
        expect(respuesta.status()).toBe(401);
        expect(respuesta.headers()['content-type'].split(';')[0]).toBe('application/problem+json');
        expect(respuesta.headers()['www-authenticate']).toBe('Bearer');
        const cuerpo = await respuesta.text();
        expect(cuerpo).not.toContain(nombre);
        expect(cuerpo).not.toContain(remitente);
      }
    }
    expect(await listar(request, servicio)).toEqual([entidad(nombre, [remitente])]);
  },
);

test(
  'AC-05 El contrato de la API describe consultar y registrar entidades con token Bearer',
  etiquetas('AC-05'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const api = await consultar(request, servicio.url + '/api/openapi.json', 200, servicio.token);
    const operaciones = api.paths['/api/entities'];
    expect(operaciones).toEqual(expect.any(Object));
    expect(operaciones.get.responses['200']).toBeDefined();
    expect(operaciones.post.responses['201']).toBeDefined();
    const esquemas = api.components.securitySchemes;
    const bearer = Object.keys(esquemas).filter(
      (nombre) => esquemas[nombre].type === 'http' && esquemas[nombre].scheme === 'bearer',
    );
    for (const operacion of [operaciones.get, operaciones.post]) {
      const exigidos = (operacion.security ?? api.security ?? []).flatMap(Object.keys);
      expect(exigidos.some((nombre: string) => bearer.includes(nombre))).toBe(true);
    }
  },
);
