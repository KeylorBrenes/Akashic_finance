import { expect, type APIRequestContext } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import type { Servicio } from './fixture';

export type Entidad = { id: string; name: string; senders: string[] };

export const marca = () => randomUUID().replaceAll('-', '').slice(0, 10);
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
