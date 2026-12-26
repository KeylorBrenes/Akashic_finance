import { readFile } from 'node:fs/promises';

type Paso = (orden: string) => Promise<string>;

// Every text drawn on the screen, in drawing order, as «control: text» (the driver leaves them next
// to the capture). What is typed inside a field is not part of them.
export async function lineas(paso: Paso) {
  const linea = await paso('shot pantalla');
  const ruta = linea.slice('ok shot pantalla '.length).replace(/\.png$/, '.txt');
  return (await readFile(ruta, 'utf8')).split('\n').filter((texto) => texto.includes(': '));
}

export async function textos(paso: Paso) {
  return (await lineas(paso)).map((texto) => texto.slice(texto.indexOf(': ') + 2));
}
