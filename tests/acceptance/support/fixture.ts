import { test as base, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { spawn, type ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { requireBinary } from './binary';
import { admin, databaseUrl } from './database';

type Servicio = {
  url: string;
  crearBase(): Promise<void>;
  iniciar(opciones?: { clave: string; registrar: (linea: string) => void }): Promise<void>;
  abrirCliente(): Promise<(paso: string) => Promise<void>>;
};

export const test = base.extend<{ servicio: Servicio }>({
  servicio: async ({ request }, use, info) => {
    const bind = '127.0.0.1:' + (Number(process.env.AES_PORT_5080 ?? 5080) + 1 + info.workerIndex);
    const url = 'http://' + bind;
    const db = 'finanzas_acc_' + randomUUID().replaceAll('-', '') + '_' + info.workerIndex;
    const procesos: ChildProcess[] = [];
    let creada = false;

    async function crearBase() {
      requireBinary('finanzas-server');
      await admin('CREATE DATABASE ' + db);
      creada = true;
    }

    async function iniciar(opciones?: { clave: string; registrar: (linea: string) => void }) {
      const baseUrl = new URL(databaseUrl(db));
      if (opciones) baseUrl.password = opciones.clave;
      const server = spawn(requireBinary('finanzas-server'), [], {
        env: { ...process.env, FINANZAS_BIND: bind, DATABASE_URL: baseUrl.href },
        stdio: opciones ? ['ignore', 'pipe', 'pipe'] : ['ignore', 'inherit', 'inherit'],
      });
      procesos.push(server);
      if (opciones) {
        for (const input of [server.stdout, server.stderr]) {
          if (input) createInterface({ input }).on('line', opciones.registrar);
        }
      }
      await once(server, 'spawn');
      await expect
        .poll(
          async () => {
            const response = await request
              .get(url + '/api/health', { timeout: 1500 })
              .catch(() => null);
            return response?.status();
          },
          { timeout: 12000 },
        )
        .toBe(200);
      expect(server.exitCode).toBeNull();
    }

    async function abrirCliente() {
      const driver = spawn(requireBinary('finanzas-ui-driver'), ['--interactive'], {
        env: { ...process.env, FINANZAS_API_URL: url },
        stdio: ['pipe', 'pipe', 'inherit'],
      });
      procesos.push(driver);
      const lines = createInterface({ input: driver.stdout })[Symbol.asyncIterator]();
      await once(driver, 'spawn');
      async function paso(command: string) {
        driver.stdin.write(command + '\n');
        const { value } = await lines.next();
        expect(value, command).toMatch(/^ok /);
      }
      await paso('goto inicio');
      return paso;
    }

    try {
      await use({ url, crearBase, iniciar, abrirCliente });
    } finally {
      for (const child of procesos.reverse()) {
        if (child.pid && child.exitCode === null && child.signalCode === null) {
          const closed = once(child, 'close');
          child.kill();
          await closed;
        }
      }
      if (creada) await admin('DROP DATABASE ' + db + ' WITH (FORCE)');
    }
  },
});
