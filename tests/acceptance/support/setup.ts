import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { expect } from '@playwright/test';
import { binary } from './binary';
import { admin, port } from './database';

export default async function setup() {
  // Sin servidor, cada prueba debe informar su propio binario faltante.
  if (!existsSync(binary('finanzas-server'))) return;
  const available = () =>
    admin('SELECT 1').then(
      () => true,
      () => false,
    );
  if (await available()) return;
  const name = 'akashic-finanzas-acceptance-pg';
  const docker = (...args: string[]) => execFileSync('docker', args, { encoding: 'utf8' });
  const existe = () => docker('ps', '-a', '--filter', 'name=^/' + name + '$', '-q').trim();
  if (!existe()) {
    try {
      docker(
        'create',
        '--name',
        name,
        '-p',
        `127.0.0.1:${port}:5432`,
        '-e',
        'POSTGRES_USER=finanzas',
        '-e',
        'POSTGRES_PASSWORD=finanzas',
        'public.ecr.aws/docker/library/postgres:17-alpine',
      );
    } catch (error) {
      // Otra ejecución puede haber creado el contenedor compartido en paralelo.
      if (!existe()) throw error;
    }
  }
  if (docker('inspect', '--format', '{{.State.Running}}', name).trim() !== 'true') {
    docker('start', name);
  }
  await expect.poll(available, { timeout: 30000 }).toBe(true);
}
