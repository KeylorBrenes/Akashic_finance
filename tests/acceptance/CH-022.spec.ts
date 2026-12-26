import { expect, type APIRequestContext } from '@playwright/test';
import { consultar } from './support/api';
import { capturar, esperarColor, sinImagen, tema } from './support/captura';
import { completar, cuentas } from './support/cuentas';
import { fallarEscrituras } from './support/database';
import { entidades, iniciar, marca, registrar, type Entidad } from './support/entidades';
import { test, type Servicio } from './support/fixture';
import { abrir, formularioQueNoCabe } from './support/formulario-largo';
import { lineas } from './support/pantalla';

type Paso = (orden: string) => Promise<string>;

const deCH022 = (criterio: string) => ({ tag: ['@CH-022', '@CH-022-' + criterio] });

const CUENTA = {
  agregar: 'agregar-cuenta',
  titulo: 'Nueva cuenta',
  guardar: 'guardar-cuenta',
  cancelar: 'cancelar-cuenta',
  pregunta: '¿Descartar esta cuenta?',
};
const ENTIDAD = {
  agregar: 'agregar-entidad',
  titulo: 'Nueva entidad',
  guardar: 'guardar-entidad',
  cancelar: 'cancelar-entidad',
  pregunta: '¿Descartar esta entidad?',
};
type Alta = typeof CUENTA;

// One entity of its own and the client on «Cuentas y entidades».
async function enCuentas(servicio: Servicio, request: APIRequestContext) {
  await iniciar(servicio);
  const m = marca();
  const remitente = `avisos-${m}@banco.example`;
  const banco = await registrar(request, servicio, 'Banco ' + m, [remitente]);
  const paso = await servicio.abrirCliente();
  await paso('goto cuentas');
  await paso(`expect "${banco.name}"`);
  return { paso, m, banco, remitente };
}

async function pulsar(paso: Paso, ...teclas: string[]) {
  for (const tecla of teclas) await paso('press ' + tecla);
}
const veces = (cuantas: number, tecla: string) => Array<string>(cuantas).fill(tecla);

async function abrirAlta(paso: Paso, alta: Alta) {
  await paso('click ' + alta.agregar);
  await paso(`expect "${alta.titulo}"`);
}

// The dialog is gone and the screen is the list again.
async function cerrado(paso: Paso) {
  await paso('expect "Agregar entidad"');
  await paso('absent Guardar');
  await paso('absent Descartar');
}

// The question takes the place of the form.
async function pregunta(paso: Paso, alta: Alta) {
  await paso(`expect "${alta.pregunta}"`);
  await paso('expect Descartar');
  await paso('absent Guardar');
  await paso('absent Cancelar');
}

// Back from the question to the form.
async function formulario(paso: Paso, alta: Alta) {
  await paso(`expect "${alta.titulo}"`);
  await paso('expect Guardar');
  await paso('absent Descartar');
}

// The options of the list that is open; none if no list is.
async function opciones(paso: Paso) {
  return (await lineas(paso))
    .filter((linea) => linea.startsWith('options: '))
    .map((linea) => linea.slice('options: '.length));
}

// The focus is on the list that offers `opcion`: Enter opens it and Escape closes only the list.
async function focoEnLista(paso: Paso, opcion: string) {
  await pulsar(paso, 'enter');
  expect(await opciones(paso), 'la lista con el foco').toContain(opcion);
  await pulsar(paso, 'escape');
  expect(await opciones(paso), 'la lista se cerró').toEqual([]);
}

async function hayAviso(paso: Paso, id: string) {
  expect(await lineas(paso)).toEqual(
    expect.arrayContaining([expect.stringMatching(new RegExp('^' + id + ': '))]),
  );
}

test(
  'AC-01 «Agregar cuenta» y «Agregar entidad» abren su formulario en un diálogo sobre la tabla, con el cursor en el primer campo',
  deCH022('AC-01'),
  async ({ servicio, request }) => {
    const { paso, banco, remitente } = await enCuentas(servicio, request);
    await abrirAlta(paso, CUENTA);
    for (const texto of [
      'Entidad',
      'Alias',
      'Tipo',
      'Moneda',
      'Últimos 4',
      'Guardar',
      'Cancelar',
    ]) {
      await paso(`expect "${texto}"`);
    }
    // The table and the menu are still there.
    await paso(`expect "${remitente}"`);
    await paso('expect Inicio');
    await focoEnLista(paso, banco.name);
    await paso('click cerrar-dialogo');
    await cerrado(paso);

    await abrirAlta(paso, ENTIDAD);
    for (const texto of ['Nombre', 'Remitentes', 'Guardar', 'Cancelar', remitente, 'Inicio']) {
      await paso(`expect "${texto}"`);
    }
    // Only from «Nombre» do two Tabs reach «Guardar»: Enter there asks to fix the empty form.
    await pulsar(paso, 'tab', 'tab', 'enter');
    await hayAviso(paso, 'entidad-estado');
  },
);

// `color` seen through the dialog's backdrop, #2a142563.
function oscurecido(color: string) {
  const alfa = 0x63 / 0xff;
  const velo = [0x2a, 0x14, 0x25];
  return (
    '#' +
    velo
      .map((v, i) => {
        const original = parseInt(color.slice(1 + i * 2, 3 + i * 2), 16);
        return Math.round(original * (1 - alfa) + v * alfa)
          .toString(16)
          .padStart(2, '0');
      })
      .join('')
  );
}

test(
  'AC-01 Con el diálogo abierto, el menú y el fondo se ven oscurecidos',
  deCH022('AC-01'),
  async ({ servicio, request }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    const { paso } = await enCuentas(servicio, request);
    const antes = await capturar(servicio, paso, 'antes');
    esperarColor(antes, 2, 797, tema.side);
    esperarColor(antes, 1277, 797, tema.paper);
    for (const alta of [CUENTA, ENTIDAD]) {
      await abrirAlta(paso, alta);
      const abierto = await capturar(servicio, paso, 'abierto');
      esperarColor(abierto, 2, 797, oscurecido(tema.side));
      esperarColor(abierto, 1277, 797, oscurecido(tema.paper));
      await paso('click cerrar-dialogo');
      await cerrado(paso);
    }
  },
);

test(
  'AC-02 En «Nueva cuenta», Tab y Mayús+Tab dan la vuelta por la X, los seis campos, Guardar y Cancelar',
  deCH022('AC-02'),
  async ({ servicio, request }) => {
    const { paso, banco } = await enCuentas(servicio, request);
    await abrirAlta(paso, CUENTA);
    // Entidad, Alias, Tipo, Moneda, Últimos 4, Buzón, Guardar, Cancelar, X and Entidad again.
    await pulsar(paso, 'tab', 'tab');
    await focoEnLista(paso, 'Ahorro');
    await pulsar(paso, 'tab');
    await focoEnLista(paso, 'CRC');
    await pulsar(paso, ...veces(6, 'tab'));
    await focoEnLista(paso, banco.name);
    // Backwards: X, Cancelar, Guardar, Buzón, Últimos 4, Moneda, Tipo, Alias, Entidad.
    await pulsar(paso, ...veces(6, 'shift-tab'));
    await focoEnLista(paso, 'CRC');
    await pulsar(paso, ...veces(3, 'shift-tab'));
    await focoEnLista(paso, banco.name);
    // Past the X and Cancelar is «Guardar».
    await pulsar(paso, ...veces(3, 'shift-tab'), 'enter');
    await paso('expect "Elegí la entidad de la cuenta."');
    await paso('expect "Nueva cuenta"');
  },
);

test(
  'AC-02 En «Nueva entidad», Tab y Mayús+Tab dan la vuelta sin salir del diálogo, también por «Remitentes»',
  deCH022('AC-02'),
  async ({ servicio, request }) => {
    const { paso, m } = await enCuentas(servicio, request);
    const nombre = 'Vuelta ' + m;
    const remitente = `vuelta-${m}@banco.example`;
    await abrirAlta(paso, ENTIDAD);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    // From «Remitentes»: Guardar, Cancelar, X, Nombre, Remitentes, twice over, and then «Guardar».
    await pulsar(paso, ...veces(11, 'tab'));
    // And backwards a whole turn: it stays on «Guardar».
    await pulsar(paso, ...veces(5, 'shift-tab'), 'enter');
    await paso(`expect "${remitente}"`);
    await cerrado(paso);
    // Tab wrote nothing into «Remitentes».
    expect(await entidades(request, servicio)).toContainEqual(
      expect.objectContaining({ name: nombre, senders: [remitente] }),
    );
  },
);

test(
  'AC-02 Un clic en el menú o en la tabla no cierra el diálogo ni hace nada de lo que hay detrás',
  deCH022('AC-02'),
  async ({ servicio, request }) => {
    const { paso, m } = await enCuentas(servicio, request);
    await abrirAlta(paso, CUENTA);
    for (const control of ['nav-inicio', 'agregar-entidad', 'nav-cuentas']) {
      await paso('click ' + control);
      await formulario(paso, CUENTA);
      await paso('absent "Nueva entidad"');
      await paso('absent "Conectado a la API"');
    }
    await paso('click cerrar-dialogo');
    await cerrado(paso);

    const nombre = 'Fuera ' + m;
    const remitente = `fuera-${m}@banco.example`;
    await abrirAlta(paso, ENTIDAD);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    for (const control of ['nav-inicio', 'agregar-cuenta']) {
      await paso('click ' + control);
      await formulario(paso, ENTIDAD);
      await paso('absent "Nueva cuenta"');
      await paso('absent "Conectado a la API"');
    }
    await paso('click guardar-entidad');
    await paso(`expect "${remitente}"`);
    await cerrado(paso);
    expect(await entidades(request, servicio)).toContainEqual(
      expect.objectContaining({ name: nombre, senders: [remitente] }),
    );
  },
);

test(
  'AC-02 En la pregunta, el foco da la vuelta entre la X y «Descartar» y un clic detrás no hace nada',
  deCH022('AC-02'),
  async ({ servicio, request }) => {
    const { paso, m } = await enCuentas(servicio, request);
    const nombre = 'Pregunta ' + m;
    const remitente = `pregunta-${m}@banco.example`;
    await abrirAlta(paso, ENTIDAD);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    await pulsar(paso, 'escape');
    await pregunta(paso, ENTIDAD);
    for (const control of ['nav-inicio', 'agregar-cuenta', 'nav-cuentas']) {
      await paso('click ' + control);
      await pregunta(paso, ENTIDAD);
      await paso('absent "Nueva cuenta"');
      await paso('absent "Conectado a la API"');
    }
    await paso('click cerrar-dialogo');
    await formulario(paso, ENTIDAD);
    await pulsar(paso, 'escape');
    await pregunta(paso, ENTIDAD);
    // X, Descartar, X.
    await pulsar(paso, 'shift-tab', 'shift-tab', 'enter');
    await formulario(paso, ENTIDAD);
    await paso('click guardar-entidad');
    await paso(`expect "${remitente}"`);
    expect(await entidades(request, servicio)).toContainEqual(
      expect.objectContaining({ name: nombre, senders: [remitente] }),
    );
  },
);

for (const alta of [CUENTA, ENTIDAD]) {
  test(
    `AC-03 «${alta.titulo}» sin tocar se cierra sin preguntar con Escape, la X o «Cancelar», y el foco vuelve a su botón`,
    deCH022('AC-03'),
    async ({ servicio, request }) => {
      const { paso } = await enCuentas(servicio, request);
      for (const cerrar of ['press escape', 'click cerrar-dialogo', 'click ' + alta.cancelar]) {
        await abrirAlta(paso, alta);
        await paso(cerrar);
        await cerrado(paso);
        // Enter presses the focused button: the one that opened the dialog.
        await pulsar(paso, 'enter');
        await formulario(paso, alta);
        await paso('click cerrar-dialogo');
        await cerrado(paso);
      }
    },
  );
}

test(
  'AC-03 Con una lista desplegada, el primer Escape cierra solo la lista, haya o no algo escrito',
  deCH022('AC-03'),
  async ({ servicio, request }) => {
    const { paso, m, banco } = await enCuentas(servicio, request);
    await abrirAlta(paso, CUENTA);
    await focoEnLista(paso, banco.name);
    await formulario(paso, CUENTA);
    await pulsar(paso, 'escape');
    await cerrado(paso);

    await abrirAlta(paso, CUENTA);
    await paso(`fill cuenta-alias "A ${m}"`);
    await paso('click cuenta-moneda');
    expect(await opciones(paso)).toContain('USD');
    await pulsar(paso, 'escape');
    expect(await opciones(paso)).toEqual([]);
    await formulario(paso, CUENTA);
    await pulsar(paso, 'escape');
    await pregunta(paso, CUENTA);

    // The same after having gone through the question.
    await paso('click cerrar-dialogo');
    await formulario(paso, CUENTA);
    await paso('click cuenta-tipo');
    expect(await opciones(paso)).toContain('Ahorro');
    await pulsar(paso, 'escape');
    expect(await opciones(paso)).toEqual([]);
    await formulario(paso, CUENTA);
  },
);

test(
  'AC-03 Si borro todo lo escrito, el formulario vuelve a estar intacto y se cierra sin preguntar',
  deCH022('AC-03'),
  async ({ servicio, request }) => {
    const { paso, banco } = await enCuentas(servicio, request);
    await abrirAlta(paso, ENTIDAD);
    await paso('fill entidad-nombre "A"');
    await paso('fill entidad-remitentes "b"');
    await paso('fill entidad-nombre ""');
    await paso('fill entidad-remitentes ""');
    await paso('click cerrar-dialogo');
    await cerrado(paso);

    // Also after having seen the question.
    await abrirAlta(paso, ENTIDAD);
    await paso('fill entidad-nombre "A"');
    await pulsar(paso, 'escape');
    await pregunta(paso, ENTIDAD);
    await pulsar(paso, 'escape');
    await formulario(paso, ENTIDAD);
    await paso('fill entidad-nombre ""');
    await paso('click cancelar-entidad');
    await cerrado(paso);
    expect((await entidades(request, servicio)).map((e) => e.id)).toEqual([banco.id]);
  },
);

test(
  'AC-03 Después de guardar o de descartar, el siguiente formulario abre intacto y se cierra sin preguntar',
  deCH022('AC-03'),
  async ({ servicio, request }) => {
    const { paso, m } = await enCuentas(servicio, request);
    const nombre = 'Guardada ' + m;
    const remitente = `guardada-${m}@banco.example`;
    await abrirAlta(paso, ENTIDAD);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    await paso('click guardar-entidad');
    await paso(`expect "${remitente}"`);
    await cerrado(paso);
    await abrirAlta(paso, ENTIDAD);
    await pulsar(paso, 'escape');
    await cerrado(paso);
    expect((await entidades(request, servicio)).filter((e) => e.name === nombre)).toHaveLength(1);

    await abrirAlta(paso, CUENTA);
    await paso('fill cuenta-alias "A"');
    await pulsar(paso, 'escape');
    await pregunta(paso, CUENTA);
    await paso('click descartar-cambios');
    await cerrado(paso);
    await abrirAlta(paso, ENTIDAD);
    await formulario(paso, ENTIDAD);
    await paso('click cerrar-dialogo');
    await cerrado(paso);
  },
);

test(
  'AC-04 Un solo espacio ya cuenta: se me pregunta, con el foco en la X, y «Descartar» no guarda nada',
  deCH022('AC-04'),
  async ({ servicio, request }) => {
    const { paso } = await enCuentas(servicio, request);
    await abrirAlta(paso, CUENTA);
    await paso('fill cuenta-alias " "');
    await paso('click cancelar-cuenta');
    await pregunta(paso, CUENTA);
    await paso('expect "Se pierde lo que escribiste."');
    // Enter as soon as it appears does not discard: the focus is on the X.
    await pulsar(paso, 'enter');
    await formulario(paso, CUENTA);
    await pulsar(paso, 'escape');
    await pregunta(paso, CUENTA);
    await pulsar(paso, 'tab', 'tab', 'enter');
    await formulario(paso, CUENTA);
    await pulsar(paso, 'escape');
    await pregunta(paso, CUENTA);
    await pulsar(paso, 'tab', 'enter');
    await cerrado(paso);
    expect(await cuentas(request, servicio)).toEqual([]);
  },
);

test(
  'AC-04 Con la X o Escape vuelvo de la pregunta con todo lo escrito y elegido, y puedo guardarlo',
  deCH022('AC-04'),
  async ({ servicio, request }) => {
    const { paso, m, banco } = await enCuentas(servicio, request);
    const alias = 'Ahorro ' + m;
    const buzon = `buzon-${m}@banco.example`;
    await abrirAlta(paso, CUENTA);
    await completar(paso, {
      entidad: banco.name,
      alias,
      tipo: 'Ahorro',
      moneda: 'USD',
      ultimos4: '0042',
      buzon,
    });
    for (const [cerrar, volver] of [
      ['press escape', 'press escape'],
      ['click cancelar-cuenta', 'click cerrar-dialogo'],
      ['click cerrar-dialogo', 'click cerrar-dialogo'],
    ]) {
      await paso(cerrar);
      await pregunta(paso, CUENTA);
      await paso(volver);
      await formulario(paso, CUENTA);
      expect(await lineas(paso)).toEqual(
        expect.arrayContaining([
          'cuenta-entidad: ' + banco.name,
          'cuenta-tipo: Ahorro',
          'cuenta-moneda: USD',
        ]),
      );
    }
    await paso('click guardar-cuenta');
    await paso(`expect "Cuenta registrada: ${alias}"`);
    expect(await cuentas(request, servicio)).toEqual([
      expect.objectContaining({
        entity_id: banco.id,
        alias,
        kind: 'savings',
        currency: 'USD',
        last4: '0042',
        mailbox: buzon,
      }),
    ]);
  },
);

test(
  'AC-04 Cualquier campo por sí solo basta para que se me pregunte, y sigue ahí al volver',
  deCH022('AC-04'),
  async ({ servicio, request }) => {
    const { paso, banco } = await enCuentas(servicio, request);
    const casos: [Alta, string, string?][] = [
      [CUENTA, `select cuenta-entidad "${banco.name}"`, 'cuenta-entidad: ' + banco.name],
      [CUENTA, 'fill cuenta-alias "a"'],
      [CUENTA, 'select cuenta-tipo "Crédito"', 'cuenta-tipo: Crédito'],
      [CUENTA, 'select cuenta-moneda "CRC"', 'cuenta-moneda: CRC'],
      [CUENTA, 'fill cuenta-ultimos4 "7"'],
      [CUENTA, 'fill cuenta-buzon "b"'],
      [ENTIDAD, 'fill entidad-nombre "a"'],
      [ENTIDAD, 'fill entidad-remitentes "b"'],
    ];
    for (const [alta, orden, elegido] of casos) {
      await abrirAlta(paso, alta);
      await paso(orden);
      await pulsar(paso, 'escape');
      await pregunta(paso, alta);
      await pulsar(paso, 'escape');
      await formulario(paso, alta);
      if (elegido) expect(await lineas(paso)).toContain(elegido);
      // Still something to lose.
      await paso('click ' + alta.cancelar);
      await pregunta(paso, alta);
      await paso('click descartar-cambios');
      await cerrado(paso);
    }

    // Emptying one field does not make the form untouched while another choice remains.
    await abrirAlta(paso, CUENTA);
    await paso('select cuenta-moneda "USD"');
    await paso('fill cuenta-alias "A"');
    await paso('fill cuenta-alias ""');
    await paso('click cancelar-cuenta');
    await pregunta(paso, CUENTA);
    await paso('click cerrar-dialogo');
    await formulario(paso, CUENTA);
    expect(await lineas(paso)).toContain('cuenta-moneda: USD');
  },
);

test(
  'AC-04 Con «Descartar» se cierra, no se guarda nada y «Nueva cuenta» abre vacío',
  deCH022('AC-04'),
  async ({ servicio, request }) => {
    const { paso, m, banco } = await enCuentas(servicio, request);
    await abrirAlta(paso, CUENTA);
    await completar(paso, {
      entidad: banco.name,
      alias: 'Descartada ' + m,
      tipo: 'Débito',
      moneda: 'CRC',
      ultimos4: '1234',
      buzon: `descartado-${m}@banco.example`,
    });
    await paso('click cerrar-dialogo');
    await pregunta(paso, CUENTA);
    await paso('click descartar-cambios');
    await cerrado(paso);
    await paso(`absent "Descartada ${m}"`);
    expect(await cuentas(request, servicio)).toEqual([]);

    await abrirAlta(paso, CUENTA);
    expect(await lineas(paso)).toEqual(
      expect.arrayContaining([
        'cuenta-entidad: Elegí',
        'cuenta-tipo: Elegí',
        'cuenta-moneda: Elegí',
      ]),
    );
    // Untouched: it closes at once, so the three text fields are empty too.
    await paso('click cerrar-dialogo');
    await cerrado(paso);
  },
);

test(
  'AC-04 Un salto de línea en «Remitentes» cuenta como escrito y «Descartar» lo elimina',
  deCH022('AC-04'),
  async ({ servicio, request }) => {
    const { paso, banco } = await enCuentas(servicio, request);
    await abrirAlta(paso, ENTIDAD);
    await paso('click entidad-remitentes');
    await pulsar(paso, 'enter', 'escape');
    await pregunta(paso, ENTIDAD);
    await paso('click descartar-cambios');
    await cerrado(paso);
    expect((await entidades(request, servicio)).map((e) => e.id)).toEqual([banco.id]);
    await abrirAlta(paso, ENTIDAD);
    await pulsar(paso, 'escape');
    await cerrado(paso);
  },
);

test(
  'AC-04 Después de un error al guardar se me sigue preguntando, y vuelvo con lo escrito para reintentar',
  deCH022('AC-04'),
  async ({ servicio, request }) => {
    const { paso, m, banco } = await enCuentas(servicio, request);
    const nombre = 'Reintento ' + m;
    const remitente = `z-falla-${m}@banco.example`;
    await abrirAlta(paso, ENTIDAD);
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`fill entidad-remitentes "${remitente}"`);
    const reparar = await fallarEscrituras(servicio.base, 'z-falla-' + m);
    await paso('click guardar-entidad');
    await paso('expect "No pude guardar la entidad. Intentá de nuevo."');
    await pulsar(paso, 'escape');
    await pregunta(paso, ENTIDAD);
    await paso('click cerrar-dialogo');
    await formulario(paso, ENTIDAD);
    expect((await entidades(request, servicio)).map((e) => e.id)).toEqual([banco.id]);
    await reparar();
    await paso('click guardar-entidad');
    await paso(`expect "${remitente}"`);
    await cerrado(paso);
    expect((await entidades(request, servicio)).filter((e) => e.name === nombre)).toEqual([
      expect.objectContaining({ senders: [remitente] }),
    ]);
  },
);

test(
  'AC-05 Si el diálogo no cabe, las teclas de página y Tab mueven su contenido, el título y la X siguen a la vista y la pantalla de atrás no se mueve',
  deCH022('AC-05'),
  async ({ servicio, request }) => {
    const { cliente, paso, tecla, entidad } = await formularioQueNoCabe(servicio, request);
    // The entities are listed after the one in the form: one in view and one below the window.
    const lista = (await entidades(request, servicio)).map((e) => e.name);
    const [aLaVista, debajo] = [lista[1], lista[lista.length - 1]];
    const referencia = await abrir(servicio, 360);
    await referencia.paso('goto cuentas');
    await referencia.paso(`expect "${aLaVista}"`);
    await referencia.paso(`absent "${debajo}"`);
    const fondoQuieto = async () => {
      await paso(`expect "${aLaVista}"`);
      await paso(`absent "${debajo}"`);
    };
    await fondoQuieto();

    // Tab, from the mailbox field to «Guardar», which comes into view.
    await tecla('tab');
    await paso('expect Guardar');
    await paso('expect "Nueva cuenta"');
    await fondoQuieto();

    // Past either end the keys change nothing.
    for (const vuelta of [1, 2]) {
      await tecla('pageup', 5);
      await paso('absent Guardar');
      await paso('expect "Nueva cuenta"');
      await paso('click cuenta-entidad');
      expect(await opciones(paso)).toContain(entidad.name);
      await tecla('escape');
      await fondoQuieto();

      await tecla('pagedown', 5);
      await paso('expect Guardar');
      await paso('expect "Nueva cuenta"');
      expect(await cliente.enviar('click cuenta-entidad'), 'vuelta ' + vuelta).toMatch(
        /^FAIL .*no está visible/,
      );
      await fondoQuieto();
    }
    // The X stayed in view.
    await paso('click cerrar-dialogo');
    await paso('expect "¿Descartar esta cuenta?"');
  },
);
