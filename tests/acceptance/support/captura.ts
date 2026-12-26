import { expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Servicio } from './fixture';
import { leerPng } from './png';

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
