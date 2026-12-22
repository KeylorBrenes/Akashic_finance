# CH-008 — Plan técnico

Solo cambia el arnés del proyecto (`ci/` y `.claude/aes.env`, rutas protegidas), así que no hay tareas de programador: el arreglo va en un PR `spec/CH-008-ci`, después de este.

## Contrato
- `.claude/aes.env`:
  - `AES_API_CMD="node ci/manual-server.mjs"`
  - `AES_DB_VALUE="postgres://finanzas:finanzas@127.0.0.1:55432/{db}"`. `with-servers.sh` reemplaza `{db}` por una ruta temporal; el arrancador la descarta y pone el nombre de la base.
- `ci/manual-server.mjs` (nuevo):
  1. Lee `DATABASE_URL` y conserva solo el servidor y las credenciales.
  2. Se conecta a la base `postgres` con el paquete `pg` de `tests/acceptance`. Si el servidor rechaza la conexión y es el local de `55432`, arranca (o crea) el contenedor compartido `akashic-finanzas-acceptance-pg`, con la misma imagen y opciones que `tests/acceptance/support/setup.ts`, y espera a que responda.
  3. Crea una base `manual_<momento>_<pid>` y arranca `target/debug/finanzas-server` con su `DATABASE_URL`.
  4. Con `SIGTERM`, `SIGINT` o el fin del servicio, detiene el servicio y borra la base. `with-servers.sh` mata el grupo un segundo después de `SIGTERM`, y en Windows sin aviso: por eso cada arranque borra también las bases `manual_*` de más de 3 horas, nunca una reciente, que puede ser de otra ejecución.
  5. Si no puede preparar la base, escribe `No se pudo preparar la base de la prueba manual: <causa>` en la salida de error, sin credenciales, y sale con un código distinto de 0. `with-servers.sh` muestra esa salida y falla.

## Condiciones de las comprobaciones
- Usan `with-servers.sh -- <comando>` con la configuración de `aes.env`, no `aes-servers.sh`: su estado es del worktree y chocaría con una demo abierta.
- Las direcciones y los puertos salen de `AES_RUN_API_HEALTH`, nunca literales. `AES_DB_VALUE` del entorno tiene prioridad sobre `aes.env`: sirve para AC-03 con un puerto cerrado.
- El contenedor del pre-push tiene Postgres en `127.0.0.1:55432`, pero puede no tener Docker ni `psql`: para mirar las bases, `pg` desde `tests/acceptance`.
- Ninguna detiene ni borra el Postgres compartido, y ninguna cuenta todas las bases: otras ejecuciones crean las suyas a la vez.
- Entran en la regresión de cada PR: unos segundos cada una, sin compilar.
