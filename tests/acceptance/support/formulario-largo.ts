import { expect, type APIRequestContext } from '@playwright/test';
import { consultar } from './api';
import { completar } from './cuentas';
import { iniciar, marca, registrar, type Entidad } from './entidades';
import type { Servicio } from './fixture';

// `paso` must succeed. `tecla` does not require it: what proves a key works is what is seen after.
export async function abrir(servicio: Servicio, ancho?: number) {
  const cliente = await servicio.lanzarCliente({ ancho });
  const paso = async (orden: string) => {
    const linea = await cliente.enviar(orden);
    expect(linea, orden).toMatch(/^ok /);
    return linea;
  };
  const tecla = async (nombre: string, veces = 1) => {
    for (let i = 0; i < veces; i++) await cliente.enviar('press ' + nombre);
  };
  await paso('goto inicio');
  return { cliente, paso, tecla };
}

// Entities with two senders each, returned in the order in which they are listed.
export async function registrarVarias(
  request: APIRequestContext,
  servicio: Servicio,
  cuantas: number,
): Promise<Entidad[]> {
  const m = marca();
  for (let i = 0; i < cuantas; i++) {
    await registrar(request, servicio, `Banco ${i} ${m}`, [
      `avisos${i}-${m}@banco.example`,
      `alertas${i}-${m}@banco.example`,
    ]);
  }
  return consultar(request, servicio.url + '/api/entities', 200, servicio.token);
}

// «Nueva cuenta» at 360 px with an address error long enough to push «Guardar» out of the window.
// The focus is left in the mailbox field, the one to correct. The other seven entities make the
// screen behind the form taller than the window too.
export async function formularioQueNoCabe(servicio: Servicio, request: APIRequestContext) {
  await iniciar(servicio);
  const m = marca();
  // Registered first, so that it is in view when «Cuentas» opens.
  const entidad = await registrar(request, servicio, 'Aval ' + m, [`avisos-${m}@banco.example`]);
  await registrarVarias(request, servicio, 7);
  const cliente = await abrir(servicio, 360);
  const { paso } = cliente;
  await paso('goto cuentas');
  await paso(`expect "${entidad.name}"`);
  await paso('click agregar-cuenta');
  await paso('expect "Nueva cuenta"');
  const alias = 'Ahorro ' + m;
  await completar(paso, {
    entidad: entidad.name,
    alias,
    tipo: 'Ahorro',
    moneda: 'CRC',
    ultimos4: '0042',
    buzon: 'direccion sin arroba '.repeat(60).trim(),
  });
  await paso('click guardar-cuenta');
  await paso('expect "Revisá esta dirección"');
  await paso('absent Guardar');
  return { ...cliente, m, alias, entidad };
}
