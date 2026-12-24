import { expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test, type Servicio } from './support/fixture';
import { leerPng, type Imagen } from './support/png';

const tokens = join(__dirname, '../../docs/design/tokens/akashic-tokens.json');
const tema = JSON.parse(readFileSync(tokens, 'utf8')).RosaDeTe as { side: string; paper: string };
// The library draws nothing on Windows: AC-03 applies there, not the image.
const sinImagen = process.platform === 'win32';

type Paso = (orden: string) => Promise<string>;

// Takes the capture and returns the image the step reports.
async function capturar(servicio: Servicio, paso: Paso, nombre: string) {
  const ruta = join(servicio.carpetaTemporal, 'finanzas-ui-driver', nombre + '.png');
  expect(await paso('shot ' + nombre)).toBe(`ok shot ${nombre} ${ruta}`);
  return { ruta, ...leerPng(ruta) };
}

const iguales = (a: Imagen, b: Imagen) => a.pixeles.equals(b.pixeles);

// A flat zone of the image has the theme's colour: opaque, and red and blue not swapped.
function esperarColor(imagen: Imagen, x: number, y: number, hex: string) {
  const [r, g, b, alfa] = imagen.punto(x, y);
  const esperado = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const desvio = Math.max(...[r, g, b].map((v, i) => Math.abs(v - esperado[i])));
  expect(desvio, `píxel (${x}, ${y}) = ${r},${g},${b}; se esperaba ${hex}`).toBeLessThanOrEqual(2);
  expect(alfa, `opacidad en (${x}, ${y})`).toBe(255);
}

async function conServicio(servicio: Servicio) {
  await servicio.crearBase();
  await servicio.iniciar();
  return servicio.abrirCliente();
}

test(
  'AC-01 Al tomar capturas en Inicio y en Cuentas obtengo un PNG de 1280 × 800 de la pantalla de ese momento',
  { tag: ['@CH-020', '@CH-020-AC-01'] },
  async ({ servicio }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    await servicio.crearBase();
    await servicio.iniciar();
    const cliente = await servicio.lanzarCliente();
    const paso: Paso = async (orden) => {
      const linea = await cliente.enviar(orden);
      expect(linea, orden).toMatch(/^ok /);
      return linea;
    };
    await paso('goto inicio');
    await paso('expect "Conectado a la API"');
    const inicio = await capturar(servicio, paso, 'a');
    await paso('goto cuentas');
    await paso('expect "Todavía no hay entidades."');
    const cuentas = await capturar(servicio, paso, 'b');
    await paso('goto inicio');
    await paso('expect "Conectado a la API"');
    const vuelta = await capturar(servicio, paso, 'c');

    for (const imagen of [inicio, cuentas, vuelta]) {
      expect([imagen.ancho, imagen.alto]).toEqual([1280, 800]);
    }
    expect(iguales(inicio, cuentas), 'Inicio y Cuentas se ven distintas').toBe(false);
    expect(iguales(vuelta, inicio), 'al volver a Inicio se ve Inicio').toBe(true);
    esperarColor(inicio, 2, 797, tema.side);
    esperarColor(inicio, 1277, 797, tema.paper);
    // The texts stay next to the image (D-05).
    expect(await readFile(inicio.ruta.replace(/\.png$/, '.txt'), 'utf8')).toContain(
      'Conectado a la API',
    );
    expect(await cliente.cerrar(), 'sin pasos fallidos el driver sale con 0').toBe(0);
  },
);

test(
  'AC-01 La captura cambia cuando escribo en el alta, y al repetir un nombre queda la última pantalla',
  { tag: ['@CH-020', '@CH-020-AC-01'] },
  async ({ servicio }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    const paso = await conServicio(servicio);
    await paso('expect "Conectado a la API"');
    const primera = await capturar(servicio, paso, 'vista');
    await paso('goto cuentas');
    await paso('expect "Todavía no hay entidades."');
    const segunda = await capturar(servicio, paso, 'vista');
    const referencia = await capturar(servicio, paso, 'referencia');
    expect(iguales(segunda, primera), 'la captura repetida no es la anterior').toBe(false);
    expect(iguales(segunda, referencia), 'la captura repetida es la pantalla actual').toBe(true);

    await paso('click agregar-entidad');
    await paso('expect "Nueva entidad"');
    const vacio = await capturar(servicio, paso, 'vacio');
    const nombre = 'Banco ' + randomUUID();
    await paso(`fill entidad-nombre "${nombre}"`);
    await paso(`expect "${nombre}"`);
    const escrito = await capturar(servicio, paso, 'escrito');
    expect(iguales(escrito, vacio), 'lo escrito se ve en la captura').toBe(false);
  },
);

test(
  'AC-02 Con --width 640 y 1600 la captura tiene ese ancho, 800 de alto y la interfaz llega al borde derecho',
  { tag: ['@CH-020', '@CH-020-AC-02'] },
  async ({ servicio }) => {
    test.skip(sinImagen, 'Windows: sin dibujo sin ventana');
    for (const ancho of [640, 1600]) {
      const paso = await servicio.abrirCliente(undefined, undefined, ancho);
      await paso('expect Reintentar');
      const imagen = await capturar(servicio, paso, 'ancho-' + ancho);
      expect([imagen.ancho, imagen.alto]).toEqual([ancho, 800]);
      esperarColor(imagen, ancho - 3, 797, tema.paper);
    }
  },
);

test(
  'AC-03 En una máquina que no puede dibujar, la captura falla sin dejar la imagen anterior y los demás pasos siguen',
  { tag: ['@CH-020', '@CH-020-AC-03'] },
  async ({ servicio }) => {
    const carpeta = join(servicio.carpetaTemporal, 'finanzas-ui-driver');
    await mkdir(carpeta, { recursive: true });
    await writeFile(join(carpeta, 'p.png'), 'captura anterior');
    await writeFile(join(carpeta, 'conservar.png'), 'otra captura');
    const cliente = await servicio.lanzarCliente({
      entorno: {
        VK_DRIVER_FILES: '/nonexistent',
        __EGL_VENDOR_LIBRARY_FILENAMES: '/nonexistent',
      },
    });
    expect(await cliente.enviar('goto inicio')).toMatch(/^ok /);
    expect(await cliente.enviar('expect Reintentar')).toMatch(/^ok /);
    expect(await cliente.enviar('shot p')).toMatch(
      /^FAIL shot p: no se pudo dibujar la ventana: \S/,
    );
    expect(await cliente.enviar('expect Reintentar')).toMatch(/^ok /);
    expect(await cliente.cerrar(), 'un paso falló').toBe(1);
    expect(existsSync(join(carpeta, 'p.png')), 'no queda la imagen anterior').toBe(false);
    expect(await readFile(join(carpeta, 'conservar.png'), 'utf8')).toBe('otra captura');
  },
);
