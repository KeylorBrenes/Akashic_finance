import { test as base, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { mkdir, writeFile, rm } from 'node:fs/promises';
import { stripVTControlCharacters } from 'node:util';
import { spawn, type ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { requireBinary } from './binary';
import { admin, databaseUrl } from './database';

type Opciones = { clave?: string; registrar?: (linea: string) => void };
export type Servicio = {
  base: string;
  token: string;
  registro: string[];
  guardarToken(valor: string): Promise<void>;
  probarArranque(token: string | undefined): Promise<void>;
  url: string;
  crearBase(): Promise<void>;
  iniciar(opciones?: Opciones): Promise<void>;
  carpetaTemporal: string;
  lanzarCliente(opciones?: OpcionesCliente): Promise<Cliente>;
  abrirCliente(
    valor?: string | null,
    direccion?: string,
    ancho?: number,
  ): Promise<(paso: string) => Promise<string>>;
};
type OpcionesCliente = {
  valor?: string | null;
  direccion?: string;
  ancho?: number;
  entorno?: Record<string, string>;
};
// The driver in interactive mode: one answer line per step, and its exit code once the input closes.
export type Cliente = {
  enviar(paso: string): Promise<string>;
  cerrar(): Promise<number | null>;
};

export const test = base.extend<{ servicio: Servicio }>({
  servicio: async ({ request }, use, info) => {
    const bind = '127.0.0.1:' + (Number(process.env.AES_PORT_5080 ?? 5080) + 1 + info.workerIndex);
    const url = 'http://' + bind;
    const db = 'finanzas_acc_' + randomUUID().replaceAll('-', '') + '_' + info.workerIndex;
    const procesos: ChildProcess[] = [];
    const token = randomUUID().replaceAll('-', '');
    const registro: string[] = [];
    const archivo = info.outputPath('token.txt');
    const guardarToken = (valor: string) => writeFile(archivo, valor);
    let creada = false;

    async function crearBase() {
      requireBinary('finanzas-server');
      await admin('CREATE DATABASE ' + db);
      creada = true;
    }

    function lanzar(valor: string | undefined, opciones?: Opciones) {
      const baseUrl = new URL(databaseUrl(db));
      if (opciones?.clave) baseUrl.password = opciones.clave;
      const server = spawn(requireBinary('finanzas-server'), [], {
        env: {
          ...process.env,
          FINANZAS_BIND: bind,
          DATABASE_URL: baseUrl.href,
          FINANZAS_DESKTOP_TOKEN: valor,
        },
        stdio: ['ignore', 'pipe', 'pipe'],
      });
      procesos.push(server);
      for (const input of [server.stdout, server.stderr]) {
        createInterface({ input }).on('line', (linea) => {
          registro.push(stripVTControlCharacters(linea));
          opciones?.registrar?.(linea);
        });
      }
      return server;
    }

    async function probarArranque(valor: string | undefined) {
      const server = lanzar(valor);
      const cerrado = once(server, 'close');
      await expect
        .poll(async () => {
          if (server.exitCode !== null) return 'salió';
          const vivo = await request.get(url + '/api/health', { timeout: 1000 }).catch(() => null);
          return vivo ? 'respondió' : 'pendiente';
        })
        .not.toBe('pendiente');
      expect(server.exitCode, 'El servicio debe salir con error sin un token válido').toBeTruthy();
      await cerrado;
    }

    async function iniciar(opciones?: Opciones) {
      const server = lanzar(token, opciones);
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

    // Each test has its own temporary folder, where the driver leaves its files.
    const carpetaTemporal = info.outputPath('tmp');

    async function lanzarCliente({
      valor = token,
      direccion = url,
      ancho,
      entorno,
    }: OpcionesCliente = {}): Promise<Cliente> {
      if (valor !== null) await guardarToken(valor);
      await mkdir(carpetaTemporal, { recursive: true });
      const driver = spawn(
        requireBinary('finanzas-ui-driver'),
        [...(ancho === undefined ? [] : ['--width', String(ancho)]), '--interactive'],
        {
          env: {
            ...process.env,
            TMPDIR: carpetaTemporal,
            FINANZAS_API_URL: direccion,
            FINANZAS_UI_TOKEN_FILE: archivo,
            ...entorno,
          },
          stdio: ['pipe', 'pipe', 'inherit'],
        },
      );
      procesos.push(driver);
      const lines = createInterface({ input: driver.stdout })[Symbol.asyncIterator]();
      const cerrado = once(driver, 'close');
      await once(driver, 'spawn');
      return {
        async enviar(paso) {
          driver.stdin.write(paso + '\n');
          const { value } = await lines.next();
          return value ?? '';
        },
        async cerrar() {
          driver.stdin.end();
          const [codigo] = await cerrado;
          return codigo as number | null;
        },
      };
    }

    async function abrirCliente(valor: string | null = token, direccion = url, ancho?: number) {
      const cliente = await lanzarCliente({ valor, direccion, ancho });
      async function paso(command: string) {
        const linea = await cliente.enviar(command);
        expect(linea, command).toMatch(/^ok /);
        return linea;
      }
      await paso('goto inicio');
      return paso;
    }

    try {
      await use({
        base: db,
        url,
        token,
        registro,
        guardarToken,
        probarArranque,
        crearBase,
        iniciar,
        carpetaTemporal,
        lanzarCliente,
        abrirCliente,
      });
    } finally {
      for (const child of procesos.reverse()) {
        if (child.pid && child.exitCode === null && child.signalCode === null) {
          const closed = once(child, 'close');
          child.kill();
          await closed;
        }
      }
      await rm(archivo, { force: true });
      if (creada) await admin('DROP DATABASE ' + db + ' WITH (FORCE)');
    }
  },
});
