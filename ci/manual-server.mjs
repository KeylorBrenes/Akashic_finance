#!/usr/bin/env node
// Starts finanzas-server for the manual test and the demo, with a database of its own (CH-008).
//
// AES_API_CMD in .claude/aes.env runs it, inside with-servers.sh. It takes only the server and the
// credentials from DATABASE_URL: the path is a temporary file name that with-servers.sh puts in {db}.
// It creates the database, starts the service on it, and drops it when the service stops.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const CONTAINER = 'akashic-finanzas-acceptance-pg';
const IMAGE = 'public.ecr.aws/docker/library/postgres:17-alpine';
const LOCAL_PORT = '55432';
const READY_MS = 30_000;
// Far beyond how long aes-servers.sh keeps the servers up: a younger one may belong to another run.
const LEFTOVER_MS = 3 * 60 * 60 * 1000;

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

function urlOf(database) {
  const url = new URL(process.env.DATABASE_URL);
  url.pathname = `/${database}`;
  return url.href;
}

async function connect() {
  const { Client } = createRequire(resolve(root, 'tests/acceptance/package.json'))('pg');
  const client = new Client({
    connectionString: urlOf('postgres'),
    connectionTimeoutMillis: 2000,
  });
  // A connection lost later is reported by the query that uses it.
  client.on('error', () => {});
  await client.connect();
  return client;
}

function docker(...args) {
  const run = spawnSync('docker', args, { encoding: 'utf8' });
  if (run.error) throw run.error;
  if (run.status !== 0) throw new Error(run.stderr.trim());
}

// The same container the acceptance tests share (tests/acceptance/support/setup.ts).
function startContainer() {
  try {
    docker('start', CONTAINER);
  } catch (error) {
    if (!/no such container/i.test(error.message)) throw error;
    docker(
      'run', '-d', '--name', CONTAINER, '-p', `127.0.0.1:${LOCAL_PORT}:5432`,
      '-e', 'POSTGRES_USER=finanzas', '-e', 'POSTGRES_PASSWORD=finanzas', IMAGE,
    );
  }
}

async function admin() {
  try {
    return await connect();
  } catch (error) {
    const { hostname, port } = new URL(process.env.DATABASE_URL);
    const isShared = hostname === '127.0.0.1' && port === LOCAL_PORT;
    if (error.code !== 'ECONNREFUSED' || !isShared) throw error;
  }
  startContainer();
  const end = Date.now() + READY_MS;
  for (;;) {
    try {
      return await connect();
    } catch (error) {
      if (Date.now() > end) throw error;
      await wait(500);
    }
  }
}

const drop = (client, database) =>
  client.query(`DROP DATABASE IF EXISTS ${database} WITH (FORCE)`);

async function dropLeftovers(client) {
  const { rows } = await client.query(
    "SELECT datname FROM pg_database WHERE datname ~ '^manual_[0-9]+_[0-9]+$'",
  );
  for (const { datname } of rows) {
    if (Date.now() - Number(datname.split('_')[1]) > LEFTOVER_MS) await drop(client, datname);
  }
}

function serverBinary() {
  const name = process.platform === 'win32' ? 'finanzas-server.exe' : 'finanzas-server';
  const path = resolve(root, process.env.CARGO_TARGET_DIR || 'target', 'debug', name);
  if (!existsSync(path)) {
    console.error(`Falta ${path}. Compilalo primero: cargo build --workspace --locked`);
    process.exit(1);
  }
  return path;
}

const binary = serverBinary();
const database = `manual_${Date.now()}_${process.pid}`;
let stopping = false;
let server;
const stop = () => {
  stopping = true;
  server?.kill('SIGTERM');
};
process.on('SIGTERM', stop);
process.on('SIGINT', stop);

let client;
try {
  client = await admin();
  await dropLeftovers(client);
  await client.query(`CREATE DATABASE ${database}`);
} catch (error) {
  // The cause never carries the connection URL, so no credentials are printed.
  console.error(
    `No se pudo preparar la base de la prueba manual: ${error.message || error.code}`,
  );
  process.exit(1);
}

let code = 0;
if (!stopping) {
  server = spawn(binary, { stdio: 'inherit', env: { ...process.env, DATABASE_URL: urlOf(database) } });
  code = await new Promise((done) => {
    server.on('error', (error) => {
      console.error(`No se pudo arrancar el servicio: ${error.message}`);
      done(1);
    });
    server.on('exit', (status) => done(status ?? (stopping ? 0 : 1)));
  });
}
await drop(client, database);
await client.end();
process.exit(code);
