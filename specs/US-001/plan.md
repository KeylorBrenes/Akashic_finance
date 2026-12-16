# Plan técnico — US-001

- **Historia:** [US-001](US-001.md)
- **Contorno estructural usado:** firmas públicas de `finanzas-api`, `finanzas-server`, `finanzas-contract`, `finanzas-ui`, `finanzas-ui-driver` y `akashic-desktop` en `origin/dev` `f6bc19e`

## Contrato de interfaz

| Tipo | Definición |
|---|---|
| Configuración del servicio | `FINANZAS_DESKTOP_TOKEN` (obligatoria, 32 caracteres o más). Sin ella o más corta: el proceso sale con código ≠ 0 y escribe en su salida `Falta la variable FINANZAS_DESKTOP_TOKEN` o `FINANZAS_DESKTOP_TOKEN debe tener al menos 32 caracteres`; nunca imprime el valor |
| API, rutas abiertas | `GET /api/health`, `GET /api/ready`: sin cambios, no leen `Authorization` |
| API, rutas protegidas | Todas las demás, incluidas `/api/openapi.json`, `/api/session` y las que no existen (un 404 solo con token válido). Cabecera `Authorization: Bearer <token>`; comparación en tiempo constante |
| API, rechazo | `401`, `content-type: application/problem+json`, cabecera `WWW-Authenticate: Bearer`, cuerpo `{"type":"https://akashic.local/problems/unauthorized","title":"No autorizado","status":401,"detail":"Falta el token o no es válido."}`; idéntico sin cabecera, con esquema distinto de `Bearer` o con token equivocado. El registro escribe una línea con `token rechazado` y la ruta, nunca el token |
| API, sesión | `GET /api/session` → `200 {"consumer":"escritorio"}` (`SessionResponse` en `finanzas-contract`); en el OpenAPI con su esquema y el esquema de seguridad `bearer` |
| Cliente, token en pruebas | `finanzas-ui-driver` lee el token del archivo en `FINANZAS_UI_TOKEN_FILE` **en cada comprobación** (al abrir y en cada "Reintentar"): archivo ausente o vacío = sin token. Solo el driver; `akashic-desktop` nunca lee un token de variables ni de archivos |
| Cliente, textos de la tarjeta de estado | `Conectado a la API · versión X` · `No pude conectar con la API en <url>` (EN-001) · `Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token` · `La API rechazó el token de este cliente` · `No pude leer el llavero del sistema`; todos los estados de error con el botón `Reintentar` |
| Cliente, comprobación | `GET /api/health` (versión) y luego `GET /api/session` con el token. Sin token no se llama a `/api/session`. 401 → rechazado; red caída → `No pude conectar…` |
| CLI | `akashic-desktop guardar-token`: lee una línea de la consola sin eco, la guarda en el llavero (servicio `akashic-finanzas`, usuario `escritorio`) reemplazando la anterior; imprime `Token guardado en el llavero del sistema` (código 0) o `No encontré el llavero del sistema; el token no se guardó` (código ≠ 0). Un token vacío no se guarda: `El token está vacío; no se guardó` (código ≠ 0) |

## Corte vertical
- **Servidor:** `Config` con el token; una capa de autenticación en el router de `finanzas-api` que deja pasar solo vivo y listo; la ruta `/api/session`; el Problem 401; `compose.yaml` pasa `FINANZAS_DESKTOP_TOKEN` desde `.env`.
- **Cliente:** un trait de origen del token en `finanzas-ui` (sin dependencias de llavero); los estados nuevos de la tarjeta; la consulta de sesión en `finanzas-ui/src/api/`; el driver con su origen por archivo.
- **Llavero (TASK-002):** el origen por llavero y el subcomando en `akashic-desktop` (crate `keyring` con el Administrador de credenciales en Windows y el servicio de secretos en Linux; lectura sin eco).
- Sin migraciones.

## Tareas (3 como máximo, 04 §3)
| ID | Resultado | Criterios que pone en verde | Depende de (04 §5) | Presupuesto de producción | Superficie | Agente |
|---|---|---|---|---|---|---|
| TASK-001 | El servicio exige el token y dice de quién es | AC-01 a AC-05 | ninguna | 140 | `TASK-001.scope` | programador |
| TASK-002 | El cliente comprueba su token del llavero y lo guarda con `guardar-token` | AC-06 a AC-10 | TASK-001 (usa `SessionResponse`) | 240 | `TASK-002.scope` | programador |

Las notas de diseño y las superficies están en `TASK-NNN.md` y `TASK-NNN.scope`. El cliente y el llavero van juntos: separados, dos tareas cambiarían `akashic-desktop/src/main.rs`, y el primer cambio de la firma de `InicioView::new` ya obliga a pasarle un origen real del token. Las dos tareas comparten `Cargo.toml` y `Cargo.lock`, por eso van en serie.

**Criterios que verifican el harness:**

| Criterio | Archivos del harness que cambia | PR |
|---|---|---|
| AC-11 (la imagen sigue quedando lista) | `.github/workflows/aes-image.yml` (pasa un `FINANZAS_DESKTOP_TOKEN` desechable a `docker compose up`); `.claude/aes.env` (`AES_SERVER_ENV` con un token de demo para `aes-servers.sh`) | `spec/US-001-ci` (el workflow lo sube el dueño: la app no tiene permiso sobre workflows) |

## Riesgos técnicos y preguntas abiertas
- `keyring` en Linux: la nota de TASK-002 elige `async-secret-service` (zbus, Rust puro) para no pedir `libdbus` en la CI. Si aun así pidiera una biblioteca del sistema, el programador reporta BLOCKED y la biblioteca se agrega a `.github/actions/aes-stack` en un PR `spec/`.
- Dependencias nuevas (piden `aes:deps-approved`): `subtle` (TASK-001), `keyring` y `rpassword` (TASK-002).

## Para consolidar al cierre
- Catálogo de diseño: la capa de autenticación (rutas abiertas por lista explícita) y el origen del token del cliente.
- ADR: propuesta "autenticación por token por consumidor" si EN-002 la reutiliza.
