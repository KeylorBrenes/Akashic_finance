import { expect, type APIRequestContext, type APIResponse } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { readFile } from 'node:fs/promises';
import { createServer, request as pedirHttp } from 'node:http';
import type { AddressInfo } from 'node:net';
import { consultar } from './support/api';
import { fallarEscrituras } from './support/database';
import { iniciar, marca, normalizada, registrar, type Entidad } from './support/entidades';
import { test, type Servicio } from './support/fixture';

type Cuenta = {
  id: string;
  entity_id: string;
  alias: string;
  kind: string;
  currency: string;
  last4: string | null;
  mailbox: string | null;
};
type Datos = Record<string, unknown>;
type Paso = (orden: string) => Promise<string>;

const TIPOS: Record<string, string> = {
  savings: 'Ahorro',
  checking: 'Corriente',
  credit_card: 'Crédito',
  debit_card: 'Débito',
  digital_wallet: 'Billetera digital',
};
const COLUMNAS = ['Entidad', 'Alias', 'Tipo', 'Moneda', 'Últimos 4', 'Buzón', 'Remitentes'];
const SIN_ENTIDAD = 'Elegí la entidad de la cuenta.';
const SIN_ALIAS = 'Escribí el alias de la cuenta.';
const ALIAS_LARGO = 'El alias admite hasta 60 caracteres.';
const ALIAS_CONTROL = 'El alias tiene caracteres que no se pueden guardar.';
const ALIAS_CON_NUMERO = 'El alias no puede llevar un número de cuenta o tarjeta.';
const SIN_TIPO = 'Elegí el tipo de la cuenta.';
const SIN_MONEDA = 'Elegí la moneda de la cuenta.';
const SIN_DIGITOS = 'Escribí los últimos 4 dígitos. Solo una billetera digital puede no tenerlos.';
const DIGITOS_MAL = 'Escribí solo los últimos 4 dígitos.';
const ALIAS_REPETIDO = 'Esa entidad ya tiene una cuenta con ese alias.';
const DATOS_REPETIDOS =
  'Esa entidad ya tiene una cuenta con el mismo tipo, moneda y últimos 4 dígitos.';
const NO_EXISTE = 'Esa entidad ya no existe. Elegí otra.';
const NO_GUARDADA = 'No pude guardar la cuenta. Intentá de nuevo.';
const NUMERO_LARGO = '4111111111111111';

const deUS003 = (criterio: string) => ({ tag: ['@US-003', '@US-003-' + criterio] });
const autorizacion = (servicio: Servicio) => ({ Authorization: 'Bearer ' + servicio.token });

function pedirAlta(
  request: APIRequestContext,
  servicio: Servicio,
  data: Datos | Buffer,
  headers: Record<string, string> = autorizacion(servicio),
) {
  return request.post(servicio.url + '/api/accounts', {
    data,
    headers: { 'Content-Type': 'application/json', ...headers },
    maxRedirects: 0,
  });
}

async function crearCuenta(
  request: APIRequestContext,
  servicio: Servicio,
  data: Datos,
): Promise<Cuenta> {
  const respuesta = await pedirAlta(request, servicio, data);
  expect(respuesta.status(), 'alta de ' + JSON.stringify(data)).toBe(201);
  return respuesta.json();
}

const cuentas = (request: APIRequestContext, servicio: Servicio): Promise<Cuenta[]> =>
  consultar(request, servicio.url + '/api/accounts', 200, servicio.token);

const entidades = (request: APIRequestContext, servicio: Servicio): Promise<Entidad[]> =>
  consultar(request, servicio.url + '/api/entities', 200, servicio.token);

// The order of the listing is not part of the API contract.
const porId = (lista: Cuenta[]) => [...lista].sort((a, b) => a.id.localeCompare(b.id));

// What an account must look like: the service chooses the id.
const cuenta = (datos: Omit<Cuenta, 'id'>): Cuenta => ({
  id: expect.any(String) as unknown as string,
  ...datos,
});

async function problema(respuesta: APIResponse, status: number, caso: string) {
  expect(respuesta.status(), caso).toBe(status);
  expect(respuesta.headers()['content-type'].split(';')[0], caso).toBe('application/problem+json');
  return respuesta.json();
}

async function invalida(respuesta: APIResponse, field: string, detail: string, caso: string) {
  expect(await problema(respuesta, 422, caso), caso).toMatchObject({
    type: expect.stringMatching(/\/invalid-account$/),
    status: 422,
    field,
    detail,
  });
}

async function repetida(respuesta: APIResponse, en: 'alias' | 'datos', caso: string) {
  expect(await problema(respuesta, 409, caso), caso).toMatchObject({
    type: expect.stringMatching(en === 'alias' ? /\/alias-conflict$/ : /\/account-conflict$/),
    status: 409,
    field: en === 'alias' ? 'alias' : 'last4',
    detail: en === 'alias' ? ALIAS_REPETIDO : DATOS_REPETIDOS,
  });
}

async function unaEntidad(request: APIRequestContext, servicio: Servicio, m: string, sufijo = '') {
  return registrar(request, servicio, `Banco ${sufijo}${m}`, [
    `avisos-${sufijo.trim().toLowerCase()}${m}@banco.example`,
  ]);
}

// Every text drawn on the screen, in drawing order (the driver leaves them next to the capture).
// What is typed inside a field is not part of them.
async function textos(paso: Paso) {
  const linea = await paso('shot pantalla');
  const ruta = linea.slice('ok shot pantalla '.length).replace(/\.png$/, '.txt');
  return (await readFile(ruta, 'utf8'))
    .split('\n')
    .filter((texto) => texto.includes(': '))
    .map((texto) => texto.slice(texto.indexOf(': ') + 2));
}

// The table as a list of rows of seven cells: whatever follows the seven headings.
async function filas(paso: Paso) {
  const todos = await textos(paso);
  const inicio = todos.findIndex((_, i) => COLUMNAS.every((c, j) => todos[i + j] === c));
  expect(inicio, 'encabezados de la tabla en ' + JSON.stringify(todos)).toBeGreaterThanOrEqual(0);
  const celdas = todos.slice(inicio + COLUMNAS.length);
  const resultado: string[][] = [];
  for (let i = 0; i < celdas.length; i += COLUMNAS.length) {
    resultado.push(celdas.slice(i, i + COLUMNAS.length));
  }
  return resultado;
}

// Rows expected from what the API holds: grouped as the entities are listed, then as registered.
async function filasEsperadas(
  request: APIRequestContext,
  servicio: Servicio,
  enOrdenDeAlta: Cuenta[],
) {
  return (await entidades(request, servicio)).flatMap((entidad) => {
    const remitentes = entidad.senders.join(', ');
    const propias = enOrdenDeAlta.filter(({ entity_id }) => entity_id === entidad.id);
    if (!propias.length) return [[entidad.name, '—', '—', '—', '—', '—', remitentes]];
    return propias.map((c) => [
      entidad.name,
      c.alias,
      TIPOS[c.kind],
      c.currency,
      c.last4 ?? '—',
      c.mailbox ?? '—',
      remitentes,
    ]);
  });
}

async function abrirCuentas(servicio: Servicio, nombre: string, direccion?: string) {
  const paso = await servicio.abrirCliente(undefined, direccion);
  await paso('goto cuentas');
  await paso(`expect "${nombre}"`);
  return paso;
}

async function abrirAltaCuenta(servicio: Servicio, nombre: string, direccion?: string) {
  const paso = await abrirCuentas(servicio, nombre, direccion);
  await paso('click agregar-cuenta');
  await paso('expect "Nueva cuenta"');
  return paso;
}

type Formulario = {
  entidad?: string;
  alias?: string;
  tipo?: string;
  moneda?: string;
  ultimos4?: string;
  buzon?: string;
};

async function completar(paso: Paso, f: Formulario) {
  if (f.entidad) await paso(`select cuenta-entidad "${f.entidad}"`);
  if (f.alias) await paso(`fill cuenta-alias "${f.alias}"`);
  if (f.tipo) await paso(`select cuenta-tipo "${f.tipo}"`);
  if (f.moneda) await paso(`select cuenta-moneda "${f.moneda}"`);
  if (f.ultimos4) await paso(`fill cuenta-ultimos4 "${f.ultimos4}"`);
  if (f.buzon) await paso(`fill cuenta-buzon "${f.buzon}"`);
}

test(
  'AC-01 Agrego una cuenta desde el escritorio, veo su fila completa, la entidad sin cuentas conserva la suya y sigue al volver a abrir el cliente',
  deUS003('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m, 'Uno ');
    await registrar(request, servicio, 'Banco Vacio ' + m, [`vacio-${m}@banco.example`]);
    const alias = 'Planilla ' + m;
    const buzon = `buzon-${m}@banco.example`;
    const paso = await abrirAltaCuenta(servicio, banco.name);
    await completar(paso, {
      entidad: banco.name,
      alias: `  ${alias}  `,
      tipo: 'Ahorro',
      moneda: 'CRC',
      ultimos4: '0042',
      buzon: `  ${buzon.toUpperCase()}  `,
    });
    await paso('click guardar-cuenta');
    await paso(`expect "Cuenta registrada: ${alias}"`);
    await paso(`expect "${buzon}"`);
    await paso('absent Cancelar');

    const guardadas = await cuentas(request, servicio);
    expect(guardadas).toEqual([
      cuenta({
        entity_id: banco.id,
        alias,
        kind: 'savings',
        currency: 'CRC',
        last4: '0042',
        mailbox: buzon,
      }),
    ]);
    const esperadas = await filasEsperadas(request, servicio, guardadas);
    expect(await filas(paso)).toEqual(esperadas);

    const reabierto = await abrirCuentas(servicio, alias);
    expect(await filas(reabierto)).toEqual(esperadas);
  },
);

test(
  'AC-01 Veo las filas agrupadas por entidad y en el orden de alta, con «—» en los datos que faltan',
  deUS003('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const a = await unaEntidad(request, servicio, m, 'A ');
    await unaEntidad(request, servicio, m, 'B ');
    const c = await unaEntidad(request, servicio, m, 'C ');
    const nueva = (entidad: Entidad, alias: string, last4: string) =>
      crearCuenta(request, servicio, {
        entity_id: entidad.id,
        alias: `${alias} ${m}`,
        kind: 'checking',
        currency: 'USD',
        last4,
        mailbox: `comun-${m}@banco.example`,
      });
    // Registered against the alphabetical order, and interleaved between entities.
    const enOrden = [
      await nueva(c, 'Zeta', '0001'),
      await crearCuenta(request, servicio, {
        entity_id: a.id,
        alias: 'Monedero ' + m,
        kind: 'digital_wallet',
        currency: 'CRC',
      }),
      await nueva(c, 'Media', '0002'),
      await nueva(a, 'Beta', '0003'),
      await nueva(c, 'Alfa', '0004'),
    ];
    const paso = await abrirCuentas(servicio, 'Alfa ' + m);
    expect(await filas(paso)).toEqual(await filasEsperadas(request, servicio, enOrden));
    await paso('expect "Agregar cuenta"');
    await paso('expect "Agregar entidad"');
  },
);

test(
  'AC-01 Registro una cuenta de cada tipo, en colones y en dólares, y cada fila muestra lo que elegí',
  deUS003('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const paso = await abrirCuentas(servicio, banco.name);
    const elegidas = Object.entries(TIPOS).map(([kind, tipo], i) => ({
      kind,
      tipo,
      currency: i % 2 ? 'USD' : 'CRC',
      alias: `Cuenta ${i} ${m}`,
      last4: `010${i}`,
      mailbox: `buzon${i}-${m}@banco.example`,
    }));
    for (const c of elegidas) {
      await paso('click agregar-cuenta');
      await completar(paso, {
        entidad: banco.name,
        alias: c.alias,
        tipo: c.tipo,
        moneda: c.currency,
        ultimos4: c.last4,
        buzon: c.mailbox,
      });
      await paso('click guardar-cuenta');
      await paso(`expect "Cuenta registrada: ${c.alias}"`);
    }
    const esperadas = elegidas.map(({ kind, currency, alias, last4, mailbox }) =>
      cuenta({ entity_id: banco.id, alias, kind, currency, last4, mailbox }),
    );
    const guardadas = await cuentas(request, servicio);
    const enOrden = [...guardadas].sort((a, b) => a.alias.localeCompare(b.alias));
    expect(enOrden).toEqual(esperadas);
    expect(await filas(paso)).toEqual(await filasEsperadas(request, servicio, enOrden));
  },
);

test(
  'AC-01 Entre dos entidades con el mismo nombre elijo por sus remitentes y la cuenta queda en la elegida',
  deUS003('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Banco Homonimo ' + m;
    const primera = [`a-${m}@banco.example`];
    const segunda = [`b-${m}@banco.example`, `c-${m}@banco.example`];
    await registrar(request, servicio, nombre, primera);
    const elegida = await registrar(request, servicio, nombre, segunda);
    const alias = 'Elegida ' + m;
    const paso = await abrirAltaCuenta(servicio, nombre);
    await completar(paso, {
      entidad: elegida.senders.join(', '),
      alias,
      tipo: 'Corriente',
      moneda: 'USD',
      ultimos4: '1234',
    });
    await paso('click guardar-cuenta');
    await paso(`expect "Cuenta registrada: ${alias}"`);
    const guardadas = await cuentas(request, servicio);
    expect(guardadas).toEqual([
      cuenta({
        entity_id: elegida.id,
        alias,
        kind: 'checking',
        currency: 'USD',
        last4: '1234',
        mailbox: null,
      }),
    ]);
    expect(await filas(paso)).toEqual(await filasEsperadas(request, servicio, guardadas));
  },
);

test(
  'AC-01 «Agregar cuenta» aparece cuando ya hay una entidad y «Cancelar» vuelve al listado sin crear nada',
  deUS003('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Banco Primero ' + m;
    const remitente = `avisos-${m}@banco.example`;
    const paso = await servicio.abrirCliente();
    await paso('goto cuentas');
    await paso('expect "Todavía no hay entidades."');
    await paso('expect "Agregar entidad"');
    await paso('absent "Agregar cuenta"');

    await paso('click agregar-entidad');
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    await paso('click guardar-entidad');
    await paso(`expect "${remitente}"`);
    await paso('expect "Agregar cuenta"');
    await paso('expect "Agregar entidad"');

    await paso('click agregar-cuenta');
    await completar(paso, {
      entidad: nombre,
      alias: 'No guardada ' + m,
      tipo: 'Débito',
      moneda: 'CRC',
      ultimos4: '5678',
    });
    await paso('click cancelar-cuenta');
    await paso(`expect "${remitente}"`);
    await paso('absent Cancelar');
    expect(await filas(paso)).toEqual([[nombre, '—', '—', '—', '—', '—', remitente]]);
    expect(await cuentas(request, servicio)).toEqual([]);
  },
);

test(
  'AC-02 Sin elegir nada veo «Elegí» en las tres listas, se me pide entidad, tipo y moneda en orden y conservo lo escrito',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const alias = 'Por partes ' + m;
    const buzon = `buzon-${m}@banco.example`;
    const paso = await abrirAltaCuenta(servicio, banco.name);
    expect((await textos(paso)).filter((texto) => texto === 'Elegí')).toHaveLength(3);
    await completar(paso, { alias, ultimos4: '9001', buzon });

    for (const [mensaje, eleccion] of [
      [SIN_ENTIDAD, { entidad: banco.name }],
      [SIN_TIPO, { tipo: 'Crédito' }],
      [SIN_MONEDA, { moneda: 'USD' }],
    ] as [string, Formulario][]) {
      await paso('click guardar-cuenta');
      await paso(`expect "${mensaje}"`);
      expect(await cuentas(request, servicio)).toEqual([]);
      await completar(paso, eleccion);
    }
    await paso('click guardar-cuenta');
    await paso(`expect "Cuenta registrada: ${alias}"`);
    expect(await cuentas(request, servicio)).toEqual([
      cuenta({
        entity_id: banco.id,
        alias,
        kind: 'credit_card',
        currency: 'USD',
        last4: '9001',
        mailbox: buzon,
      }),
    ]);
  },
);

for (const caso of [
  { titulo: 'sin alias', campo: 'alias', escrito: undefined, mensaje: SIN_ALIAS },
  {
    titulo: 'con un alias de 61 letras',
    campo: 'alias',
    escrito: 'a'.repeat(61),
    mensaje: ALIAS_LARGO,
  },
  {
    titulo: 'sin los últimos 4 dígitos',
    campo: 'ultimos4',
    escrito: undefined,
    mensaje: SIN_DIGITOS,
  },
  {
    titulo: 'con un número completo de tarjeta',
    campo: 'ultimos4',
    escrito: NUMERO_LARGO,
    mensaje: DIGITOS_MAL,
  },
  {
    titulo: 'con letras entre los dígitos',
    campo: 'ultimos4',
    escrito: '12a4',
    mensaje: DIGITOS_MAL,
  },
  {
    titulo: 'con un buzón inválido',
    campo: 'buzon',
    escrito: 'no-es-correo',
    mensaje: 'Revisá esta dirección: no-es-correo',
  },
] as const) {
  test(
    `AC-02 Al guardar ${caso.titulo} veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta`,
    deUS003('AC-02'),
    async ({ servicio, request }) => {
      await iniciar(servicio);
      const m = marca();
      const banco = await unaEntidad(request, servicio, m);
      const alias = 'Corregida ' + m;
      const buzon = `buzon-${m}@banco.example`;
      const correctos: Formulario = {
        entidad: banco.name,
        alias,
        tipo: 'Crédito',
        moneda: 'USD',
        ultimos4: '7788',
        buzon,
      };
      const paso = await abrirAltaCuenta(servicio, banco.name);
      await completar(paso, { ...correctos, [caso.campo]: caso.escrito });
      await paso('click guardar-cuenta');
      await paso(`expect "${caso.mensaje}"`);
      const visibles = await textos(paso);
      expect(visibles).toEqual(expect.arrayContaining(['Nueva cuenta', 'Crédito', 'USD']));
      expect(visibles).not.toContain('Elegí');
      expect(visibles.join('\n')).toContain(banco.name);
      expect(visibles.join('\n')).not.toContain(NUMERO_LARGO);
      expect(await cuentas(request, servicio)).toEqual([]);
      expect(servicio.registro.join('\n')).not.toContain(NUMERO_LARGO);

      // Only the wrong field is typed again: everything else must still be in the form.
      await paso(`fill cuenta-${caso.campo} "${correctos[caso.campo]}"`);
      await paso('click guardar-cuenta');
      await paso(`expect "Cuenta registrada: ${alias}"`);
      expect(await cuentas(request, servicio)).toEqual([
        cuenta({
          entity_id: banco.id,
          alias,
          kind: 'credit_card',
          currency: 'USD',
          last4: '7788',
          mailbox: buzon,
        }),
      ]);
    },
  );
}

test(
  'AC-02 La API rechaza unos últimos 4 que no son exactamente cuatro cifras, sin repetirlos ni anotarlos, y conserva los ceros',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = { entity_id: banco.id, alias: 'Digitos ' + m, kind: 'savings', currency: 'CRC' };
    for (const last4 of ['123', '12345', NUMERO_LARGO, '12a4', '١٢٣٤', '+123', '-123', '12 4']) {
      const respuesta = await pedirAlta(request, servicio, { ...datos, last4 });
      await invalida(respuesta, 'last4', DIGITOS_MAL, last4);
      expect(await respuesta.text(), last4).not.toContain(last4);
    }
    expect(await cuentas(request, servicio)).toEqual([]);
    const creada = await crearCuenta(request, servicio, { ...datos, last4: ' 0007 ' });
    expect(creada.last4).toBe('0007');
    expect(await cuentas(request, servicio)).toEqual([creada]);
    expect(servicio.registro.join('\n')).not.toContain(NUMERO_LARGO);
  },
);

test(
  'AC-02 La API exige los últimos 4 en todos los tipos menos en una billetera digital',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = { entity_id: banco.id, currency: 'CRC' };
    for (const [kind, sinDato] of [
      ['credit_card', {}],
      ['debit_card', { last4: null }],
      ['savings', { last4: '' }],
      ['checking', { last4: '   ' }],
    ] as [string, Datos][]) {
      const alias = `${kind} ${m}`;
      const respuesta = await pedirAlta(request, servicio, { ...datos, alias, kind, ...sinDato });
      await invalida(respuesta, 'last4', SIN_DIGITOS, kind);
    }
    expect(await cuentas(request, servicio)).toEqual([]);
    const billetera = await crearCuenta(request, servicio, {
      ...datos,
      alias: 'Monedero ' + m,
      kind: 'digital_wallet',
      last4: '   ',
      mailbox: '',
    });
    expect(billetera).toEqual(
      cuenta({
        entity_id: banco.id,
        alias: 'Monedero ' + m,
        kind: 'digital_wallet',
        currency: 'CRC',
        last4: null,
        mailbox: null,
      }),
    );
    expect(await cuentas(request, servicio)).toEqual([billetera]);
  },
);

test(
  'AC-02 La API admite un alias de 1 a 60 caracteres sin contar los extremos y rechaza los de control',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = { entity_id: banco.id, kind: 'savings', currency: 'CRC' };
    let n = 1000;
    const con = (alias: string) => ({ ...datos, alias, last4: String(n++) });
    for (const [caso, alias, mensaje] of [
      ['vacío', '', SIN_ALIAS],
      ['solo espacios', '   ', SIN_ALIAS],
      ['61 letras', 'ñ'.repeat(61), ALIAS_LARGO],
      ['62 caracteres con acentos combinados', 'e\u0301'.repeat(31), ALIAS_LARGO],
      ['tabulación', 'a\tb', ALIAS_CONTROL],
      ['salto de línea', 'a\nb', ALIAS_CONTROL],
      ['NUL', 'a\0b', ALIAS_CONTROL],
      ['DEL', 'a\u007fb', ALIAS_CONTROL],
      ['control C1', 'a\u009fb', ALIAS_CONTROL],
    ]) {
      await invalida(await pedirAlta(request, servicio, con(alias)), 'alias', mensaje, caso);
    }
    expect(await cuentas(request, servicio)).toEqual([]);
    const aceptados = ['x', 'ñ'.repeat(60), '\u{1F4B0}'.repeat(60)];
    for (const alias of aceptados) {
      const creada = await crearCuenta(request, servicio, con(`  ${alias}  `));
      expect(creada.alias).toBe(alias);
    }
    const guardados = (await cuentas(request, servicio)).map(({ alias }) => alias);
    expect(guardados.sort()).toEqual([...aceptados].sort());
  },
);

test(
  'AC-02 La API rechaza un alias con 9 o más cifras seguidas, aunque entre ellas haya espacios o cualquier signo, sin repetirlo ni anotarlo, y admite los demás',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = { entity_id: banco.id, kind: 'savings', currency: 'CRC' };
    const numeros = [
      NUMERO_LARGO,
      '98765 4321',
      '87654-3219',
      '76543.2198',
      '654 - 321.987',
      '43210/9876',
      '32109_8765',
      '21098\u{2014}7654',
      '1357/_ 24\u{2014}(68)*9',
    ];
    // Neither what was written nor its digits put together.
    const prohibidos = numeros.flatMap((numero) => [numero, numero.replace(/\D/g, '')]);
    for (const numero of numeros) {
      const alias = 'Cuenta ' + numero;
      const respuesta = await pedirAlta(request, servicio, { ...datos, alias, last4: '1111' });
      await invalida(respuesta, 'alias', ALIAS_CON_NUMERO, alias);
      const cuerpo = await respuesta.text();
      for (const prohibido of prohibidos) expect(cuerpo, alias).not.toContain(prohibido);
    }
    expect(await cuentas(request, servicio)).toEqual([]);

    const admitidas: Cuenta[] = [];
    for (const [i, alias] of ['SINPE 8888-7777', 'Visa 4821', 'Ref 1234a56789'].entries()) {
      const creada = await crearCuenta(request, servicio, {
        ...datos,
        alias,
        last4: `222${i}`,
      });
      expect(creada.alias).toBe(alias);
      admitidas.push(creada);
    }
    expect(porId(await cuentas(request, servicio))).toEqual(porId(admitidas));
    const registro = servicio.registro.join('\n');
    for (const prohibido of prohibidos) expect(registro).not.toContain(prohibido);
  },
);

test(
  'AC-02 La API informa lo que falta en orden: entidad, alias, tipo y moneda',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos: Datos = { entity_id: '  ', alias: '', kind: ' ', currency: '' };
    for (const [field, mensaje, valor] of [
      ['entity_id', SIN_ENTIDAD, banco.id],
      ['alias', SIN_ALIAS, 'Completa ' + m],
      ['kind', SIN_TIPO, 'digital_wallet'],
      ['currency', SIN_MONEDA, 'CRC'],
    ]) {
      await invalida(await pedirAlta(request, servicio, datos), field, mensaje, field);
      datos[field] = valor;
    }
    const creada = await crearCuenta(request, servicio, datos);
    expect(await cuentas(request, servicio)).toEqual([creada]);
  },
);

test(
  'AC-02 La API señala un dato inválido por vez y comprueba al final que la entidad exista',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const datos: Datos = {
      entity_id: randomUUID(),
      alias: 'Huerfana ' + marca(),
      kind: 'Savings',
      currency: 'usd',
      last4: '1',
      mailbox: 'no-es-correo',
    };
    for (const [field, mensaje, valor] of [
      ['kind', SIN_TIPO, 'savings'],
      ['currency', SIN_MONEDA, 'USD'],
      ['last4', DIGITOS_MAL, '1234'],
      ['mailbox', 'Revisá esta dirección: no-es-correo', ''],
      ['entity_id', NO_EXISTE, 'abc'],
      ['entity_id', NO_EXISTE, '999999999999999999999999'],
      ['entity_id', NO_EXISTE, ''],
    ]) {
      await invalida(await pedirAlta(request, servicio, datos), field, mensaje, field);
      datos[field] = valor;
    }
    expect(await cuentas(request, servicio)).toEqual([]);
  },
);

test(
  'AC-02 La API aplica al buzón las reglas de los remitentes y deja que varias cuentas lo compartan',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m, 'Uno ');
    const otro = await unaEntidad(request, servicio, m, 'Dos ');
    const buzon = `avisos+alertas.${m}@mail.banco.example`;
    const datos = { entity_id: banco.id, kind: 'savings', currency: 'CRC', last4: '2468' };
    for (const mailbox of [
      'sin-arroba',
      '@banco.example',
      'avisos@',
      `banco <${buzon}>`,
      `avi sos-${m}@banco.example`,
      `${buzon}, otro-${m}@banco.example`,
      `avisós-${m}@banco.example`,
    ]) {
      const respuesta = await pedirAlta(request, servicio, {
        ...datos,
        alias: 'Mala ' + m,
        mailbox,
      });
      await invalida(respuesta, 'mailbox', `Revisá esta dirección: ${mailbox}`, mailbox);
    }
    expect(await cuentas(request, servicio)).toEqual([]);
    for (const entity_id of [banco.id, otro.id]) {
      const creada = await crearCuenta(request, servicio, {
        ...datos,
        entity_id,
        alias: 'Comparte ' + m,
        mailbox: `  ${buzon.toUpperCase()}  `,
      });
      expect(creada.mailbox).toBe(normalizada(buzon));
    }
    expect((await cuentas(request, servicio)).map(({ mailbox }) => mailbox)).toEqual([
      buzon,
      buzon,
    ]);
  },
);

test(
  'AC-02 La API rechaza un cuerpo mal formado sin repetirlo ni anotar el número que traía',
  deUS003('AC-02'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const base = `{"entity_id":"${banco.id}","alias":"Rota ${m}","kind":"savings","currency":"CRC"`;
    for (const cuerpo of [
      `${base},"last4":${NUMERO_LARGO}}`,
      `${base},"last4":["${NUMERO_LARGO}"]}`,
      `${base},"last4":"${NUMERO_LARGO}"`,
    ]) {
      const respuesta = await pedirAlta(request, servicio, Buffer.from(cuerpo));
      await problema(respuesta, 400, cuerpo);
      expect(await respuesta.text(), cuerpo).not.toContain(NUMERO_LARGO);
    }
    expect(await cuentas(request, servicio)).toEqual([]);
    expect(servicio.registro.join('\n')).not.toContain(NUMERO_LARGO);
  },
);

test(
  'AC-03 La API rechaza el mismo alias en la entidad aunque cambien las mayúsculas o los espacios; las tildes y otra entidad no chocan',
  deUS003('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m, 'Uno ');
    const otro = await unaEntidad(request, servicio, m, 'Dos ');
    const alias = 'Ahorro Ñandú ' + m;
    const datos = { entity_id: banco.id, kind: 'savings', currency: 'CRC' };
    const original = await crearCuenta(request, servicio, { ...datos, alias, last4: '0001' });
    for (const variante of [alias, alias.toUpperCase(), alias.toLowerCase(), `  ${alias}  `]) {
      const respuesta = await pedirAlta(request, servicio, {
        ...datos,
        alias: variante,
        currency: 'USD',
        last4: '0002',
      });
      await repetida(respuesta, 'alias', variante);
    }
    expect(await cuentas(request, servicio)).toEqual([original]);
    const sinTildes = await crearCuenta(request, servicio, {
      ...datos,
      alias: 'Ahorro Nandu ' + m,
      last4: '0003',
    });
    const enOtra = await crearCuenta(request, servicio, {
      ...datos,
      entity_id: otro.id,
      alias,
      last4: '0001',
    });
    expect(porId(await cuentas(request, servicio))).toEqual(porId([original, sinTildes, enOtra]));
  },
);

test(
  'AC-03 La API rechaza el mismo tipo, moneda y últimos 4 en la entidad, también en una billetera, y admite la otra moneda',
  deUS003('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m, 'Uno ');
    const otro = await unaEntidad(request, servicio, m, 'Dos ');
    const tarjeta = { entity_id: banco.id, kind: 'credit_card', currency: 'CRC', last4: '0042' };
    const billetera = { ...tarjeta, kind: 'digital_wallet', last4: '7777' };
    const creadas = [
      await crearCuenta(request, servicio, { ...tarjeta, alias: 'Tarjeta ' + m }),
      await crearCuenta(request, servicio, { ...billetera, alias: 'Monedero ' + m }),
    ];
    for (const datos of [{ ...tarjeta, last4: ' 0042 ' }, billetera]) {
      const respuesta = await pedirAlta(request, servicio, { ...datos, alias: 'Otra ' + m });
      await repetida(respuesta, 'datos', JSON.stringify(datos));
    }
    // Both rules match: either of the two is a right answer.
    const doble = await pedirAlta(request, servicio, { ...tarjeta, alias: 'Tarjeta ' + m });
    expect((await problema(doble, 409, 'alias y datos')).type).toMatch(
      /\/(alias|account)-conflict$/,
    );
    expect(porId(await cuentas(request, servicio))).toEqual(porId(creadas));

    for (const [i, cambio] of [
      { currency: 'USD' },
      { kind: 'debit_card' },
      { last4: '0043' },
      { entity_id: otro.id },
    ].entries()) {
      creadas.push(
        await crearCuenta(request, servicio, { ...tarjeta, ...cambio, alias: `Nueva ${i} ${m}` }),
      );
    }
    expect(porId(await cuentas(request, servicio))).toEqual(porId(creadas));
  },
);

test(
  'AC-03 Dos billeteras sin dígitos del mismo tipo y moneda se admiten si el alias es distinto',
  deUS003('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = { entity_id: banco.id, kind: 'digital_wallet', currency: 'CRC' };
    const uno = await crearCuenta(request, servicio, { ...datos, alias: 'Uno ' + m });
    const dos = await crearCuenta(request, servicio, { ...datos, alias: 'Dos ' + m });
    const tercero = await pedirAlta(request, servicio, { ...datos, alias: 'UNO ' + m });
    await repetida(tercero, 'alias', 'tercera billetera');
    expect(porId(await cuentas(request, servicio))).toEqual(porId([uno, dos]));
  },
);

test(
  'AC-03 La API revisa todos los datos antes de avisar que la cuenta está repetida',
  deUS003('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = {
      entity_id: banco.id,
      alias: 'Visa ' + m,
      kind: 'credit_card',
      currency: 'CRC',
      last4: '0042',
    };
    const original = await crearCuenta(request, servicio, datos);
    const conError = await pedirAlta(request, servicio, { ...datos, mailbox: 'no-es-correo' });
    await invalida(conError, 'mailbox', 'Revisá esta dirección: no-es-correo', 'buzón inválido');
    expect((await pedirAlta(request, servicio, datos)).status()).toBe(409);
    expect(await cuentas(request, servicio)).toEqual([original]);
  },
);

test(
  'AC-03 Con altas simultáneas de la misma cuenta solo una queda, tanto por alias como por datos',
  deUS003('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const base = { entity_id: banco.id, currency: 'CRC' };
    const rondas = [
      {
        conflicto: /\/alias-conflict$/,
        intento: (i: number) => ({
          ...base,
          alias: i % 2 ? `PLAN ${m}` : `Plan ${m}`,
          kind: 'savings',
          last4: `200${i}`,
        }),
      },
      {
        conflicto: /\/account-conflict$/,
        intento: (i: number) => ({
          ...base,
          alias: `Simultanea ${i} ${m}`,
          kind: 'checking',
          last4: '3000',
        }),
      },
    ];
    for (const [ronda, { conflicto, intento }] of rondas.entries()) {
      const respuestas = await Promise.all(
        Array.from({ length: 8 }, (_, i) => pedirAlta(request, servicio, intento(i))),
      );
      const estados = respuestas.map((respuesta) => respuesta.status());
      expect([...estados].sort()).toEqual([201, 409, 409, 409, 409, 409, 409, 409]);
      for (const respuesta of respuestas.filter((r) => r.status() === 409)) {
        expect((await respuesta.json()).type).toMatch(conflicto);
      }
      expect(await cuentas(request, servicio)).toHaveLength(ronda + 1);
    }
  },
);

test(
  'AC-03 En el formulario veo en qué coincide, corrijo y guardo sin volver a empezar, y la otra moneda sí se registra',
  deUS003('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const original = await crearCuenta(request, servicio, {
      entity_id: banco.id,
      alias: 'Visa ' + m,
      kind: 'credit_card',
      currency: 'CRC',
      last4: '0042',
    });
    const paso = await abrirAltaCuenta(servicio, banco.name);
    await completar(paso, {
      entidad: banco.name,
      alias: `  VISA ${m}  `,
      tipo: 'Crédito',
      moneda: 'CRC',
      ultimos4: '9999',
    });
    await paso('click guardar-cuenta');
    await paso(`expect "${ALIAS_REPETIDO}"`);
    expect(await cuentas(request, servicio)).toEqual([original]);

    const alias = 'Segunda Visa ' + m;
    await completar(paso, { alias, ultimos4: '0042' });
    await paso('click guardar-cuenta');
    await paso(`expect "${DATOS_REPETIDOS}"`);
    await paso('expect "Nueva cuenta"');
    expect(await cuentas(request, servicio)).toEqual([original]);

    await completar(paso, { moneda: 'USD' });
    await paso('click guardar-cuenta');
    await paso(`expect "Cuenta registrada: ${alias}"`);
    const guardadas = await cuentas(request, servicio);
    const nueva = guardadas.filter(({ id }) => id !== original.id);
    expect(nueva).toEqual([
      cuenta({
        entity_id: banco.id,
        alias,
        kind: 'credit_card',
        currency: 'USD',
        last4: '0042',
        mailbox: null,
      }),
    ]);
    expect(await filas(paso)).toEqual(
      await filasEsperadas(request, servicio, [original, ...nueva]),
    );
  },
);

test(
  'AC-04 Si la escritura falla, la API responde un error genérico, no anota los dígitos y no queda la cuenta',
  deUS003('AC-04'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = {
      entity_id: banco.id,
      alias: 'z-falla-' + m,
      kind: 'savings',
      currency: 'CRC',
      last4: '8351',
    };
    const reparar = await fallarEscrituras(servicio.base, datos.alias);
    const respuesta = await pedirAlta(request, servicio, datos);
    await problema(respuesta, 503, 'escritura que falla');
    const cuerpo = await respuesta.text();
    for (const interno of ['fallo provocado', datos.alias, datos.last4]) {
      expect(cuerpo).not.toContain(interno);
    }
    expect(await cuentas(request, servicio)).toEqual([]);
    // Timestamps are left out: their digits could match by chance.
    const registro = servicio.registro.join('\n').replace(/\d{4}-\d\d-\d\dT[\d:.]+Z/g, '');
    expect(registro).not.toContain(datos.last4);

    await reparar();
    const creada = await crearCuenta(request, servicio, datos);
    expect(await cuentas(request, servicio)).toEqual([creada]);
  },
);

test(
  'AC-04 Si el servicio no puede completar el alta veo el error, conservo los datos, no se da por guardada y reintento',
  deUS003('AC-04'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const alias = 'z-falla-' + m;
    const buzon = `buzon-${m}@banco.example`;
    const paso = await abrirAltaCuenta(servicio, banco.name);
    await completar(paso, {
      entidad: banco.name,
      alias,
      tipo: 'Débito',
      moneda: 'USD',
      ultimos4: '6543',
      buzon,
    });
    const reparar = await fallarEscrituras(servicio.base, alias);
    await paso('click guardar-cuenta');
    await paso(`expect "${NO_GUARDADA}"`);
    await paso('expect "Nueva cuenta"');
    await paso('absent "Cuenta registrada"');
    const visibles = await textos(paso);
    expect(visibles).toEqual(expect.arrayContaining(['Débito', 'USD']));
    expect(visibles).not.toContain('Elegí');
    expect(await cuentas(request, servicio)).toEqual([]);

    await reparar();
    // Nothing is typed or chosen again: the retry sends what the form kept.
    await paso('click guardar-cuenta');
    await paso(`expect "Cuenta registrada: ${alias}"`);
    expect(await cuentas(request, servicio)).toEqual([
      cuenta({
        entity_id: banco.id,
        alias,
        kind: 'debit_card',
        currency: 'USD',
        last4: '6543',
        mailbox: buzon,
      }),
    ]);
  },
);

// Forwards everything to the service, but cuts the connection instead of answering the first
// account registration: the account is written and the client never learns it.
async function sinPrimeraRespuesta(destino: string) {
  let perdida = false;
  const servidor = createServer((entrada, salida) => {
    const reenvio = pedirHttp(
      destino + entrada.url,
      { method: entrada.method, headers: entrada.headers },
      (respuesta) => {
        if (!perdida && entrada.method === 'POST' && entrada.url === '/api/accounts') {
          perdida = true;
          respuesta.resume().on('end', () => entrada.socket.destroy());
          return;
        }
        salida.writeHead(respuesta.statusCode ?? 502, respuesta.headers);
        respuesta.pipe(salida);
      },
    );
    reenvio.on('error', () => entrada.socket.destroy());
    entrada.pipe(reenvio);
  });
  servidor.listen(0, '127.0.0.1');
  await once(servidor, 'listening');
  return {
    url: 'http://127.0.0.1:' + (servidor.address() as AddressInfo).port,
    cerrar() {
      servidor.closeAllConnections();
      servidor.close();
    },
  };
}

test(
  'AC-04 Si se pierde la respuesta del alta no se da por guardada y al reintentar no se duplica',
  deUS003('AC-04'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const alias = 'Sin respuesta ' + m;
    const intermediario = await sinPrimeraRespuesta(servicio.url);
    try {
      const paso = await abrirAltaCuenta(servicio, banco.name, intermediario.url);
      await completar(paso, {
        entidad: banco.name,
        alias,
        tipo: 'Billetera digital',
        moneda: 'CRC',
      });
      await paso('click guardar-cuenta');
      await paso(`expect "${NO_GUARDADA}"`);
      await paso('expect "Nueva cuenta"');
      await paso('absent "Cuenta registrada"');

      await paso('click guardar-cuenta');
      await paso(`expect "${ALIAS_REPETIDO}"`);
      expect((await cuentas(request, servicio)).map((c) => c.alias)).toEqual([alias]);
    } finally {
      intermediario.cerrar();
    }
  },
);

test(
  'AC-05 Con un token válido registro cuentas por la API y las recupero con sus siete datos',
  deUS003('AC-05'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    expect(await cuentas(request, servicio)).toEqual([]);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const buzon = `Avisos-${m}@Mail.Banco.Example`;
    const primera = await crearCuenta(request, servicio, {
      entity_id: `  ${banco.id}  `,
      alias: `  Mi CUENTA ${m}  `,
      kind: ' savings ',
      currency: ' USD ',
      last4: ' 0001 ',
      mailbox: `  ${buzon}  `,
    });
    expect(primera).toStrictEqual(
      cuenta({
        entity_id: banco.id,
        alias: 'Mi CUENTA ' + m,
        kind: 'savings',
        currency: 'USD',
        last4: '0001',
        mailbox: normalizada(buzon),
      }),
    );
    expect(primera.id).not.toBe('');
    const segunda = await crearCuenta(request, servicio, {
      entity_id: banco.id,
      alias: 'Monedero ' + m,
      kind: 'digital_wallet',
      currency: 'CRC',
    });
    expect(Object.keys(segunda).sort()).toEqual(Object.keys(primera).sort());
    expect([segunda.last4, segunda.mailbox]).toEqual([null, null]);
    expect(segunda.id).not.toBe(primera.id);
    const esperadas = porId([primera, segunda]);
    expect(porId(await cuentas(request, servicio))).toEqual(esperadas);
    expect(porId(await cuentas(request, servicio)), 'los id son estables').toEqual(esperadas);
  },
);

test(
  'AC-05 Sin token o con uno incorrecto la API rechaza consultar y registrar cuentas',
  deUS003('AC-05'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const banco = await unaEntidad(request, servicio, m);
    const datos = { entity_id: banco.id, kind: 'savings', currency: 'CRC' };
    const original = await crearCuenta(request, servicio, {
      ...datos,
      alias: 'Protegida ' + m,
      last4: '4321',
    });
    const intrusa = { ...datos, alias: 'Intrusa ' + m, last4: '8765' };
    const ajenos: Record<string, string>[] = [
      {},
      { Authorization: 'Bearer ' + randomUUID().replaceAll('-', '') },
    ];
    for (const headers of ajenos) {
      const consulta = await request.get(servicio.url + '/api/accounts', {
        headers,
        maxRedirects: 0,
      });
      const registro = await pedirAlta(request, servicio, intrusa, headers);
      for (const respuesta of [consulta, registro]) {
        await problema(respuesta, 401, 'sin autorización');
        expect(respuesta.headers()['www-authenticate']).toBe('Bearer');
        expect(await respuesta.text()).not.toContain(original.alias);
      }
    }
    expect(await cuentas(request, servicio)).toEqual([original]);
    const autorizada = await crearCuenta(request, servicio, intrusa);
    expect(porId(await cuentas(request, servicio))).toEqual(porId([original, autorizada]));
  },
);
