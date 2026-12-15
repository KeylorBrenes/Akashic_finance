import { existsSync } from 'node:fs';
import { resolve } from 'node:path';

const root = resolve(__dirname, '../../..');
export function binary(name: string) {
  return resolve(
    root,
    process.env.CARGO_TARGET_DIR || 'target',
    'debug',
    name + (process.platform === 'win32' ? '.exe' : ''),
  );
}

export function requireBinary(name: string) {
  const path = binary(name);
  if (!existsSync(path)) throw new Error('Compila primero: cargo build --workspace (' + name + ')');
  return path;
}
