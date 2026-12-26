import { expect, type APIRequestContext } from '@playwright/test';
import { consultar } from './support/api';
import { capturar, sinImagen, tema } from './support/captura';
import { completar, cuentas } from './support/cuentas';
import { iniciar, marca, registrar, type Entidad } from './support/entidades';
import { test, type Servicio } from './support/fixture';
import type { Imagen } from './support/png';

const deBUG011 = (criterio: string) => ({ tag: ['@BUG-011', '@BUG-011-' + criterio] });

// `paso` must succeed. `tecla` does not require it: what proves a key works is what is seen after.
async function abrir(servicio: Servicio, ancho?: number) {
  const cliente = await servicio.lanzarCliente({ ancho });
  const paso = async (orden: string) => {
    const linea = await cliente.enviar(orden);
    expect(linea, orden).toMatch(/^ok /);
    return linea;
  };
  const tecla = async (nombre: string, veces = 1) => {
    for (let i = 0; i < veces; i++) await cliente.enviar('press ' + nombre);
  };
  await paso('goto inicio');
  return { cliente, paso, tecla };
}

// Entities with two senders each, returned in the order in which they are listed.
async function registrarVarias(
  request: APIRequestContext,
  servicio: Servicio,
  cuantas: number,
): Promise<Entidad[]> {
  const m = marca();
  for (let i = 0; i < cuantas; i++) {
    await registrar(request, servicio, `Banco ${i} ${m}`, [
      `avisos${i}-${m}@banco.example`,
      `alertas${i}-${m}@banco.example`,
    ]);
  }
  return consultar(request, servicio.url + '/api/entities', 200, servicio.token);
}

// Pixels of the `muted` colour, the one of the scrollbar thumb, inside a zone of the image.
function apagados(imagen: Imagen, desdeX: number, hastaX: number) {
  const esperado = [1, 3, 5].map((i) => parseInt(tema.muted.slice(i, i + 2), 16));
  const puntos: { x: number; y: number }[] = [];
  for (let y = 0; y < imagen.alto; y++) {
    for (let x = desdeX; x < hastaX; x++) {
      const punto = imagen.punto(x, y);
      if (esperado.every((v, i) => Math.abs(punto[i] - v) <= 2)) puntos.push({ x, y });
    }
  }
  return puntos;
}

// The vertical thumb: the last 16 px of the window, where there is no text.
const pulgarVertical = (imagen: Imagen) => apagados(imagen, imagen.ancho - 16, imagen.ancho);

// A horizontal thumb: 4 to 8 rows one after another, each with a solid run of at least 36 px.
// Text never draws a run like that. Returns where each one starts.
function pulgaresHorizontales(imagen: Imagen) {
  const filas = new Map<number, number>(); // row -> start of its long run
  let inicio = 0;
  let largo = 0;
  let previo = { x: -2, y: -1 };
  for (const p of apagados(imagen, 0, imagen.ancho - 16)) {
    if (p.y === previo.y && p.x === previo.x + 1) largo++;
    else [inicio, largo] = [p.x, 1];
    if (largo === 36) filas.set(p.y, inicio);
    previo = p;
  }
  const barras: { x: number; y: number }[] = [];
  const ys = [...filas.keys()];
  for (let i = 0, j = 1; j <= ys.length; j++) {
    if (j < ys.length && ys[j] === ys[j - 1] + 1) continue;
    const grosor = j - i;
    const medio = ys[i + (grosor >> 1)];
    if (grosor >= 4 && grosor <= 8) barras.push({ x: filas.get(medio)!, y: medio });
    i = j;
  }
  return barras;
}

// The side menu at 1280 px, as drawn.
const menu = (imagen: Imagen) =>
  Buffer.concat(
    Array.from({ length: imagen.alto }, (_, y) =>
      imagen.pixeles.subarray(y * imagen.ancho * 4, (y * imagen.ancho + 216) * 4),
    ),
  );

test(
  'AC-01 Con Fin llego a la última entidad y con Inicio vuelvo al comienzo, y el menú sigue en su lugar',
  deBUG011('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const lista = await registrarVarias(request, servicio, 8);
    const [primera, ultima] = [lista[0].name, lista[lista.length - 1].name];
    const { paso, tecla } = await abrir(servicio);
    await paso('goto cuentas');
    await paso(`expect "${primera}"`);
    await paso(`absent "${ultima}"`);
    const antes = sinImagen ? undefined : await capturar(servicio, paso, 'antes');

    await tecla('end');
    await paso(`expect "${ultima}"`);
    await paso(`absent "${primera}"`);
    await paso('expect Inicio');
    await paso('expect Cuentas');
    if (antes) {
      const despues = await capturar(servicio, paso, 'despues');
      expect(menu(despues).equals(menu(antes)), 'el menú se ve igual y en el mismo lugar').toBe(
        true,
      );
    }

    await tecla('home');
    await paso(`expect "${primera}"`);
    await paso(`absent "${ultima}"`);
    await tecla('end');
    await paso(`expect "${ultima}"`);
    await paso('click nav-inicio');
    await paso('expect "Conectado a la API"');
  },
);

test(
  'AC-01 Con Av Pág avanzo hasta la última entidad y con Re Pág vuelvo al comienzo',
  deBUG011('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const lista = await registrarVarias(request, servicio, 8);
    const [primera, ultima] = [lista[0].name, lista[lista.length - 1].name];
    const { paso, tecla } = await abrir(servicio);
    await paso('goto cuentas');
    await paso(`expect "${primera}"`);
    await paso(`absent "${ultima}"`);

    // Eight entities take less than five pages; past the end the keys change nothing.
    await tecla('pagedown', 5);
    await paso(`expect "${ultima}"`);
    await paso(`absent "${primera}"`);
    await tecla('pageup', 5);
    await paso(`expect "${primera}"`);
    await paso(`absent "${ultima}"`);
  },
);

test(
  'AC-01 La barra de desplazamiento se ve mientras hay contenido fuera, acompaña el desplazamiento y no aparece si todo cabe',
  deBUG011('AC-01'),
  async ({ servicio, request }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    await iniciar(servicio);
    const m = marca();
    await registrar(request, servicio, 'Banco solo ' + m, [`solo-${m}@banco.example`]);
    const { paso, tecla } = await abrir(servicio);
    await paso('goto cuentas');
    await paso(`expect "Banco solo ${m}"`);
    const cabe = await capturar(servicio, paso, 'cabe');
    expect(pulgarVertical(cabe), 'si todo cabe no hay barra').toEqual([]);

    await registrarVarias(request, servicio, 7);
    await paso('goto inicio');
    await paso('expect "Conectado a la API"');
    const inicio = await capturar(servicio, paso, 'inicio');
    expect(pulgarVertical(inicio), 'Inicio cabe: no hay barra').toEqual([]);

    await paso('goto cuentas');
    await paso('expect "Agregar entidad"');
    await paso(`expect "Banco solo ${m}"`);
    const arriba = pulgarVertical(await capturar(servicio, paso, 'arriba'));
    expect(arriba.length, 'barra visible sin haber desplazado (D-02)').toBeGreaterThan(0);
    const columnas = new Set(arriba.map((p) => p.x)).size;
    expect(columnas, 'ancho del pulgar, de 6 px').toBeGreaterThanOrEqual(4);
    expect(columnas, 'ancho del pulgar, de 6 px').toBeLessThanOrEqual(8);
    const alto = new Set(arriba.map((p) => p.y)).size;
    expect(alto, 'largo mínimo de un control').toBeGreaterThanOrEqual(38);

    await tecla('end');
    await paso('absent "Agregar entidad"');
    const abajo = pulgarVertical(await capturar(servicio, paso, 'abajo'));
    expect(abajo.length, 'barra visible al final').toBeGreaterThan(0);
    expect(Math.min(...abajo.map((p) => p.y)), 'el pulgar bajó').toBeGreaterThan(
      Math.min(...arriba.map((p) => p.y)),
    );
  },
);

test(
  'AC-01 Al cambiar de pantalla después de desplazar, el contenido vuelve al comienzo',
  deBUG011('AC-01'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const lista = await registrarVarias(request, servicio, 8);
    const [primera, ultima] = [lista[0].name, lista[lista.length - 1].name];
    const { paso, tecla } = await abrir(servicio);
    await paso('goto cuentas');
    await paso(`expect "${primera}"`);
    await tecla('end');
    await paso(`expect "${ultima}"`);
    await paso(`absent "${primera}"`);
    await paso('click nav-inicio');
    await paso('expect "Conectado a la API"');
    await paso('click nav-cuentas');
    await paso(`expect "${primera}"`);
    await paso('expect "Agregar entidad"');
    await paso(`absent "${ultima}"`);
  },
);

// «Nueva cuenta» at 360 px with an address error long enough to push «Guardar» out of the window.
// The focus is left in the mailbox field, the one to correct. The other seven entities make the
// screen behind the form taller than the window too.
async function formularioQueNoCabe(servicio: Servicio, request: APIRequestContext) {
  await iniciar(servicio);
  const m = marca();
  // Registered first, so that it is in view when «Cuentas» opens.
  const entidad = await registrar(request, servicio, 'Aval ' + m, [`avisos-${m}@banco.example`]);
  await registrarVarias(request, servicio, 7);
  const cliente = await abrir(servicio, 360);
  const { paso } = cliente;
  await paso('goto cuentas');
  await paso(`expect "${entidad.name}"`);
  await paso('click agregar-cuenta');
  await paso('expect "Nueva cuenta"');
  const alias = 'Ahorro ' + m;
  await completar(paso, {
    entidad: entidad.name,
    alias,
    tipo: 'Ahorro',
    moneda: 'CRC',
    ultimos4: '0042',
    buzon: 'direccion sin arroba '.repeat(60).trim(),
  });
  await paso('click guardar-cuenta');
  await paso('expect "Revisá esta dirección"');
  await paso('absent Guardar');
  return { ...cliente, m, alias, entidad };
}

test(
  'AC-02 Con Tab llego a «Guardar», que queda a la vista, y guardo la cuenta una vez corregido el dato',
  deBUG011('AC-02'),
  async ({ servicio, request }) => {
    const { paso, tecla, m, alias } = await formularioQueNoCabe(servicio, request);
    // In a text field these keys belong to the field: the content stays where it is (D-03).
    await tecla('end');
    await tecla('pagedown');
    await paso('absent Guardar');

    await paso('press tab');
    await paso('expect Guardar');
    await paso('press shift-tab');
    await paso(`fill cuenta-buzon "buzon-${m}@banco.example"`);
    await paso('press tab');
    await paso('expect Guardar');
    await paso('press enter');
    // Back at the start, where the title and the notice are (D-06).
    await paso(`expect "Cuenta registrada: ${alias}"`);
    expect(await cuentas(request, servicio)).toEqual([
      expect.objectContaining({ alias, mailbox: `buzon-${m}@banco.example` }),
    ]);
  },
);

test(
  'AC-02 Con Tab llego a «Cancelar», con Mayús+Tab vuelvo al primer campo y al cancelar veo el comienzo de la pantalla',
  deBUG011('AC-02'),
  async ({ servicio, request }) => {
    const { cliente, paso, entidad } = await formularioQueNoCabe(servicio, request);
    await paso('press tab');
    await paso('press tab');
    await paso('expect Cancelar');
    expect(await cliente.enviar('click cuenta-entidad'), 'el primer campo quedó fuera').toMatch(
      /^FAIL .*no está visible/,
    );

    // Cancelar, Guardar, buzón, últimos 4, moneda, tipo, alias, entidad.
    for (let i = 0; i < 7; i++) await paso('press shift-tab');
    // It can be used: it opens and offers the entity.
    await paso('click cuenta-entidad');
    await paso(`expect "${entidad.name}"`);
    await paso('press escape');

    for (let i = 0; i < 7; i++) await paso('press tab');
    await paso('expect Cancelar');
    await paso('press enter');
    await paso('absent "Nueva cuenta"');
    // Closing the form leaves the content at its start (D-06).
    await paso('expect "Agregar cuenta"');
    expect(await cuentas(request, servicio)).toEqual([]);
  },
);

test(
  'AC-03 Llego con Tab a la tabla que no cabe y con las flechas veo las columnas de la derecha y vuelvo; si cabe, Tab no se detiene en ella',
  deBUG011('AC-03'),
  async ({ servicio, request }) => {
    await iniciar(servicio);
    const m = marca();
    const nombre = 'Zafiro ' + m;
    const remitente = `avisos-${m}@banco.example`;
    await registrar(request, servicio, nombre, [remitente]);

    // From a client just opened: inicio, cuentas; then agregar cuenta, agregar entidad, tabla.
    async function aCuentasConTeclado(ancho?: number) {
      const cliente = await abrir(servicio, ancho);
      await cliente.paso('expect "Conectado a la API"');
      for (const t of ['tab', 'tab', 'enter']) await cliente.paso('press ' + t);
      await cliente.paso(`expect "${nombre}"`);
      return cliente;
    }

    const angosta = await aCuentasConTeclado(360);
    await angosta.paso('absent Remitentes');
    for (let i = 0; i < 3; i++) await angosta.paso('press tab');
    await angosta.tecla('right', 40);
    await angosta.paso('expect Remitentes');
    await angosta.paso(`absent "${nombre}"`);
    await angosta.tecla('left', 40);
    await angosta.paso(`expect "${nombre}"`);
    await angosta.paso('absent Remitentes');

    // At 1280 px the table fits: the next Tab after «Agregar entidad» goes back to the menu.
    const ancha = await aCuentasConTeclado();
    await ancha.paso('expect Remitentes');
    for (let i = 0; i < 3; i++) await ancha.paso('press tab');
    await ancha.paso('press enter');
    await ancha.paso('expect "Conectado a la API"');
  },
);

test(
  'AC-03 La tabla que no cabe muestra una barra horizontal que se mueve con las flechas, y la que cabe no la muestra',
  deBUG011('AC-03'),
  async ({ servicio, request }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    await iniciar(servicio);
    const m = marca();
    await registrar(request, servicio, 'Zafiro ' + m, [`avisos-${m}@banco.example`]);

    const ancha = await abrir(servicio);
    await ancha.paso('goto cuentas');
    await ancha.paso('expect Remitentes');
    expect(pulgaresHorizontales(await capturar(servicio, ancha.paso, 'cabe'))).toEqual([]);

    const angosta = await abrir(servicio, 360);
    await angosta.paso('goto cuentas');
    await angosta.paso(`expect "Zafiro ${m}"`);
    const antes = pulgaresHorizontales(await capturar(servicio, angosta.paso, 'antes'));
    expect(antes, 'una barra horizontal antes de desplazar (D-02)').toHaveLength(1);

    await angosta.paso('click nav-cuentas');
    await angosta.paso(`expect "Zafiro ${m}"`);
    for (let i = 0; i < 3; i++) await angosta.paso('press tab');
    await angosta.tecla('right', 40);
    await angosta.paso('expect Remitentes');
    const despues = pulgaresHorizontales(await capturar(servicio, angosta.paso, 'despues'));
    expect(despues).toHaveLength(1);
    expect(despues[0].x, 'el pulgar se movió a la derecha').toBeGreaterThan(antes[0].x);
  },
);

test(
  'AC-03 Con la tabla más larga que la ventana, su barra horizontal se ve al pie de la parte visible',
  deBUG011('AC-03'),
  async ({ servicio, request }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    await iniciar(servicio);
    const lista = await registrarVarias(request, servicio, 8);
    const { paso } = await abrir(servicio, 360);
    await paso('goto cuentas');
    await paso(`expect "${lista[0].name}"`);
    await paso(`absent "${lista[lista.length - 1].name}"`);
    const barras = pulgaresHorizontales(await capturar(servicio, paso, 'larga'));
    expect(barras, 'barra visible sin bajar hasta el final (D-08)').toHaveLength(1);
    expect(barras[0].y, 'al pie de la ventana').toBeGreaterThan(800 - 32);
  },
);
