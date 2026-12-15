import { expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { stripVTControlCharacters } from 'node:util';
import { test } from './support/fixture';

test(
  'BUG-001 Al arrancar sin estar listo, el servicio registra el rechazo de autenticación sin revelar la contraseña',
  { tag: ['@BUG-001'] },
  async ({ servicio }) => {
    const clave = 'clave-bug-001-' + randomUUID();
    const registro: string[] = [];
    await servicio.crearBase();
    await servicio.iniciar({
      clave,
      registrar: (linea) => registro.push(stripVTControlCharacters(linea)),
    });

    const aviso = () => registro.find((linea) => linea.includes('Base de datos no disponible'));
    await expect.poll(aviso).toContain('Falló la conexión o la consulta');
    expect(registro.join('\n')).not.toContain(clave);
    expect(aviso()).toMatch(
      /Falló la conexión o la consulta: .*password authentication failed for user/,
    );
  },
);
