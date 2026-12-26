import type { APIRequestContext } from '@playwright/test';
import { consultar } from './api';
import type { Servicio } from './fixture';

export type Cuenta = {
  id: string;
  entity_id: string;
  alias: string;
  kind: string;
  currency: string;
  last4: string | null;
  mailbox: string | null;
};

export const cuentas = (request: APIRequestContext, servicio: Servicio): Promise<Cuenta[]> =>
  consultar(request, servicio.url + '/api/accounts', 200, servicio.token);

// The «Nueva cuenta» form, through the driver.
export type Formulario = {
  entidad?: string;
  alias?: string;
  tipo?: string;
  moneda?: string;
  ultimos4?: string;
  buzon?: string;
};

export async function completar(paso: (orden: string) => Promise<string>, f: Formulario) {
  if (f.entidad) await paso(`select cuenta-entidad "${f.entidad}"`);
  if (f.alias) await paso(`fill cuenta-alias "${f.alias}"`);
  if (f.tipo) await paso(`select cuenta-tipo "${f.tipo}"`);
  if (f.moneda) await paso(`select cuenta-moneda "${f.moneda}"`);
  if (f.ultimos4) await paso(`fill cuenta-ultimos4 "${f.ultimos4}"`);
  if (f.buzon) await paso(`fill cuenta-buzon "${f.buzon}"`);
}
