import { expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Servicio } from './fixture';
import { leerPng, type Imagen } from './png';

const tokens = join(__dirname, '../../../docs/design/tokens/akashic-tokens.json');
// The colours of the default theme.
export const tema = JSON.parse(readFileSync(tokens, 'utf8')).RosaDeTe as {
  side: string;
  paper: string;
  muted: string;
};
// The library draws nothing on Windows: there is no image to look at.
export const sinImagen = process.platform === 'win32';

// Takes the capture and returns the image the step reports.
export async function capturar(
  servicio: Servicio,
  paso: (orden: string) => Promise<string>,
  nombre: string,
) {
  const ruta = join(servicio.carpetaTemporal, 'finanzas-ui-driver', nombre + '.png');
  expect(await paso('shot ' + nombre)).toBe(`ok shot ${nombre} ${ruta}`);
  return { ruta, ...leerPng(ruta) };
}

// A flat zone of the image has the theme's colour: opaque, and red and blue not swapped.
export function esperarColor(imagen: Imagen, x: number, y: number, hex: string) {
  const [r, g, b, alfa] = imagen.punto(x, y);
  const esperado = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const desvio = Math.max(...[r, g, b].map((v, i) => Math.abs(v - esperado[i])));
  expect(desvio, `píxel (${x}, ${y}) = ${r},${g},${b}; se esperaba ${hex}`).toBeLessThanOrEqual(2);
  expect(alfa, `opacidad en (${x}, ${y})`).toBe(255);
}
