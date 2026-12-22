# Plan técnico — BUG-005

## Contrato de interfaz para las pruebas
- El cliente se maneja con `finanzas-ui-driver --interactive`, como en `tests/acceptance/support/fixture.ts` (`abrirCliente`). Lee la dirección del servicio de `FINANZAS_API_URL` y el token de `FINANZAS_UI_TOKEN_FILE`.
- `goto inicio` lanza, en orden, `GET /api/health` y `GET /api/session`. `goto cuentas` lanza `GET /api/entities`.
- Los textos que confirman cada pantalla son los que ya usan `US-001.spec.ts` y `US-002.spec.ts`.
- AC-01 se observa con un intermediario HTTP en `127.0.0.1` y puerto 0 (lo asigna el sistema), entre el driver y el servicio real:
  - mantiene vivas las conexiones con el cliente (sin `Connection: close`);
  - cuenta conexiones aceptadas y consultas recibidas.
- Ancla positiva antes de contar: Inicio muestra la conexión establecida, Cuentas muestra su listado y el intermediario recibió las tres consultas. Después, conexiones < consultas (D-02).

## Rebanada
Una tarea: TASK-001 (cliente compartido y limpieza de `create`).
