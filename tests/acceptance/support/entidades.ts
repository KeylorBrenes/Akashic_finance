import { expect, type APIRequestContext } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { consultar } from './api';
import type { Servicio } from './fixture';

export type Entidad = { id: string; name: string; senders: string[] };

// Letters only (hex digits shifted to a-p): the marker goes into account aliases, which reject a
// long run of digits (US-003, D-17).
export const marca = () =>
  randomUUID()
    .replaceAll('-', '')
    .slice(0, 10)
    .replace(/./g, (c) => String.fromCharCode(97 + parseInt(c, 16)));
export const normalizada = (direccion: string) => direccion.trim().toLowerCase();

export async function iniciar(servicio: Servicio) {
  await servicio.crearBase();
  await servicio.iniciar();
}

export function alta(
  request: APIRequestContext,
  servicio: Servicio,
  data: { name: string; senders: string[] },
  headers: Record<string, string> = { Authorization: 'Bearer ' + servicio.token },
) {
  return request.post(servicio.url + '/api/entities', { data, headers, maxRedirects: 0 });
}

export async function registrar(
  request: APIRequestContext,
  servicio: Servicio,
  name: string,
  senders: string[],
): Promise<Entidad> {
  const respuesta = await alta(request, servicio, { name, senders });
  expect(respuesta.status(), 'alta de ' + name).toBe(201);
  return respuesta.json();
}

export const entidades = (request: APIRequestContext, servicio: Servicio): Promise<Entidad[]> =>
  consultar(request, servicio.url + '/api/entities', 200, servicio.token);
