import { expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';

export type Imagen = {
  ancho: number;
  alto: number;
  pixeles: Buffer; // RGBA, one row after another
  punto(x: number, y: number): number[];
};

// Reads an 8-bit RGB or RGBA, non-interlaced PNG.
export function leerPng(ruta: string): Imagen {
  const bytes = readFileSync(ruta);
  expect(bytes.subarray(0, 8).toString('hex'), 'firma PNG de ' + ruta).toBe('89504e470d0a1a0a');
  expect(bytes.toString('latin1', 12, 16)).toBe('IHDR');
  const ancho = bytes.readUInt32BE(16);
  const alto = bytes.readUInt32BE(20);
  const [profundidad, color, , , entrelazado] = bytes.subarray(24, 29);
  expect([profundidad, entrelazado], 'PNG de 8 bits sin entrelazado').toEqual([8, 0]);
  expect([2, 6], 'PNG en RGB o RGBA').toContain(color);

  const datos: Buffer[] = [];
  for (let i = 8; i < bytes.length; i += 12 + bytes.readUInt32BE(i)) {
    if (bytes.toString('latin1', i + 4, i + 8) === 'IDAT') {
      datos.push(bytes.subarray(i + 8, i + 8 + bytes.readUInt32BE(i)));
    }
  }
  const crudo = inflateSync(Buffer.concat(datos));
  const canales = color === 6 ? 4 : 3;
  const fila = ancho * canales;
  expect(crudo.length).toBe((fila + 1) * alto);

  const plano = Buffer.alloc(fila * alto);
  for (let y = 0; y < alto; y++) {
    const filtro = crudo[y * (fila + 1)];
    for (let x = 0; x < fila; x++) {
      const i = y * fila + x;
      const a = x >= canales ? plano[i - canales] : 0;
      const b = y > 0 ? plano[i - fila] : 0;
      const c = x >= canales && y > 0 ? plano[i - fila - canales] : 0;
      const p = a + b - c;
      const [pa, pb, pc] = [Math.abs(p - a), Math.abs(p - b), Math.abs(p - c)];
      const paeth = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      const previsto = [0, a, b, (a + b) >> 1, paeth][filtro];
      plano[i] = (crudo[y * (fila + 1) + 1 + x] + previsto) & 255;
    }
  }

  const pixeles = Buffer.alloc(ancho * alto * 4, 255);
  for (let i = 0; i < ancho * alto; i++) {
    plano.copy(pixeles, i * 4, i * canales, (i + 1) * canales);
  }
  return {
    ancho,
    alto,
    pixeles,
    punto: (x, y) => [...pixeles.subarray((y * ancho + x) * 4, (y * ancho + x) * 4 + 4)],
  };
}
