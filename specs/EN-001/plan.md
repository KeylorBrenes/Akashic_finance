# Plan técnico — EN-001

- **Historia:** [EN-001](EN-001.md)
- **Esquema estructural usado:** ninguno: el repositorio aún no tiene código (`origin/dev` en `ac29630`). Fuentes: ADR-001, `docs/architecture.md`, perfil (*Feedback speed*), `docs/design/tokens/akashic-tokens.json`.

## Contrato de interfaz

### API (servidor `finanzas-server`)
Configuración solo por variables de entorno: `FINANZAS_BIND` (por defecto `0.0.0.0:5080`) y `DATABASE_URL` (obligatoria; si falta, el proceso sale con código ≠ 0 y un mensaje en español en stderr).

| Petición | Respuesta |
|---|---|
| `GET /api/health` | `200`, `application/json`: `{"status":"ok","version":"<x.y.z>"}`. `version` es la versión del paquete `finanzas-server` (semver). Responde 200 aunque la base no esté |
| `GET /api/ready` (base alcanzable y migraciones aplicadas) | `200`, `application/json`: `{"status":"ready"}` |
| `GET /api/ready` (base inalcanzable o migraciones sin aplicar) | `503`, `application/problem+json`: `{"type":"https://akashic.local/problems/database-unavailable","title":"Base de datos no disponible","status":503,"detail":"El servicio no puede conectar con su base de datos."}`. Cada consulta de listo que encuentra el servicio sin base vuelve a intentar conectar y migrar (tiempo máximo de conexión: 2 s); la primera que lo logra responde 200, sin reiniciar el proceso |
| `GET /api/openapi.json` | `200`, `application/json`: documento OpenAPI 3.1 (`"openapi":"3.1.x"`) con `paths` `/api/health` y `/api/ready` |
| Ruta desconocida bajo `/api/` o método no admitido | `404` / `405` con `application/problem+json` (`title` en español) |

### Interfaz (cliente de escritorio y driver)
- **Pantalla `inicio`**: una tarjeta centrada (fondo `RosaDeTe.paper`, tarjeta `RosaDeTe.card`, borde `RosaDeTe.line`, radio 16, texto `RosaDeTe.ink`).
  - Título, id `app-title`: `Akashic · Finanzas`.
  - Estado, id `api-status`: `Conectando con la API…` mientras consulta; `Conectado a la API · versión <version>` si `GET /api/health` responde 200 con el cuerpo del contrato; `No pude conectar con la API en <url>` en cualquier otro caso (error de red, otro estado, cuerpo inesperado).
  - Botón, id `retry`, texto `Reintentar`: visible solo en el estado de error; vuelve a consultar.
- **Dirección de la API:** `FINANZAS_API_URL` (por defecto `http://localhost:5080`); el driver usa además `AES_RUN_API` si está definida y `FINANZAS_API_URL` no.
- **Driver `finanzas-ui-driver`** (`AES_UI_DRIVER`, ADR-001): monta las vistas reales de `finanzas-ui` sobre la plataforma de prueba de GPUI, sin ventana, contra la API real.
  - Por argumentos: `finanzas-ui-driver [--width <px>] <pasos…>`, los pasos de `aes-probe.sh ui`: `goto <pantalla>` · `click <texto o id>` · `fill <etiqueta o id> <valor>` · `press <tecla>` · `expect <texto>` · `absent <texto>` · `wait <ms>` · `shot <nombre>`.
  - Interactivo: `finanzas-ui-driver --interactive` lee un paso por línea en stdin (palabras con comillas al estilo shell) y responde una línea por paso.
  - Salida: una línea por paso, `ok <paso>` o `FAIL <paso>: <motivo>`; al primer `FAIL` termina con código 1 (en modo interactivo sigue leyendo). Código 0 si todos pasan.
  - `expect`/`absent` esperan hasta `AES_EXPECT_TIMEOUT` ms (por defecto 5000) a que la vista se estabilice; `shot` escribe un archivo fuera del repo (PNG si la plataforma de prueba lo permite; si no, un `.txt` con el árbol de textos visibles) e imprime su ruta.
  - Sin pantalla `goto` conocida → `FAIL`; la única pantalla de EN-001 es `inicio`.

## Fixture de aceptación (QA, `tests/acceptance/`)
Reglas del perfil 3, 4, 11, 12 y 13:
- **Playwright Test** solo como corredor: `request` para la API y procesos para el driver; sin navegadores.
- `playwright.config.ts`: `fullyParallel: true`; `expect.timeout` desde `AES_EXPECT_TIMEOUT`; ningún puerto literal.
- **Binarios ya construidos**, nunca `cargo run`: `${CARGO_TARGET_DIR:-<raíz del repo>/target}/debug/finanzas-server[.exe]` y `finanzas-ui-driver[.exe]`. Si faltan, el fixture falla con el mensaje `Compila primero: cargo build --workspace`. Cada binario se exige solo en las pruebas que lo usan: las de API no necesitan el driver (TASK-001 pone en verde AC-01 a AC-04 antes de que exista).
- **Postgres**: en `localhost:55432`, usuario y clave `finanzas` (`AES_DB_VALUE`). Si no responde, el *global setup* lo levanta con Docker (`postgres:17-alpine`, contenedor `akashic-finanzas-acceptance-pg`) y espera a que acepte conexiones.
- **Por worker**: puerto `AES_PORT_5080` (5080 por defecto) + 1 + índice del worker; base propia `finanzas_acc_<run>_<worker>` creada con el cliente `pg`. El servidor se arranca con `FINANZAS_BIND=127.0.0.1:<puerto>` y `DATABASE_URL` hacia esa base, y se espera a `GET /api/health`.
- **AC-03**: el servidor se arranca con una `DATABASE_URL` hacia una base que todavía no existe (nombre único). Se comprueba 200 en vivo y 503 Problem Details en listo; luego la prueba crea la base y la siguiente consulta de listo da 200.
- **AC-06**: el driver en modo interactivo, con `FINANZAS_API_URL` hacia un puerto libre sin servidor; después la prueba arranca un servidor en ese puerto y hace `click Reintentar`.
- Ayudantes compartidos en `tests/acceptance/support/` desde la primera prueba (servidor, base, driver).

## Rebanada vertical
- Servidor: workspace de Cargo, contrato, API de salud y listo, persistencia (pool + migrador, sin tablas), binario.
- Empaquetado: `Dockerfile` multi-etapa y `compose.yaml` (servicio + Postgres).
- Cliente: tokens de Rosa de té necesarios, vista `inicio` con su modelo de estado, ventana de escritorio y driver.

## Tareas (04 §3)
| ID | Resultado | Criterios que pone en verde | Depende de (04 §5) | Presupuesto de producción | Superficie | Agente |
|---|---|---|---|---|---|---|
| TASK-001 | El servicio: vivo, listo, contrato OpenAPI, recuperación de la base | AC-01, AC-02, AC-03, AC-04 | ninguna | 280 | `TASK-001.scope` | programador |
| TASK-002 | El cliente: ventana con la tarjeta de estado y su modelo | `none` (sus pruebas técnicas) | TASK-001 | 240 | `TASK-002.scope` | programador |
| TASK-003 | El driver sin ventana y la imagen Docker con `compose.yaml` | AC-05, AC-06 (y AC-07 en el workflow de la imagen) | TASK-002 | 230 | `TASK-003.scope` | programador |

Partidas por capa para no pasar el límite de 300 líneas del perfil; van en serie porque todas tocan el `Cargo.toml` raíz.

**Criterios que verifican el harness:**

| Criterio | Archivos del harness | PR |
|---|---|---|
| AC-07 | `.github/workflows/aes-image.yml` (nuevo, por rutas, caché de capas) | `spec/EN-001-ci` (lo sube el dueño) |
| — (binarios para la aceptación, regla 3) | `ci/stack.sh`: `cargo build --workspace --locked` en `stack_validate` antes de las pruebas | `spec/EN-001-ci` |
| — (regla de dependencias del cliente, regla 7) | `ci/stack.sh` + `ci/client-deps.sh`: las crates del cliente solo dependen de `finanzas-contract` entre las del proyecto | `spec/EN-001-ci` |
| — (RED de arranque y Chromium) | `.github/workflows/aes.yml`: detectar el arranque por `Cargo.toml`; no instalar navegadores | `spec/EN-001-ci` (lo sube el dueño) |
| — (driver encendido) | `.claude/aes.env`: `AES_UI_DRIVER` | `spec/EN-001-ci` |

## Riesgos técnicos y preguntas abiertas
- La plataforma de prueba de GPUI en gpui-kit 0.13 (feature de pruebas, sin ventana) podría no permitir encontrar elementos por id ni hacer clic. Si no alcanza, TASK-003 termina BLOCKED y se vuelve al ADR-001 (D-04).
- `shot` sin ventana puede no producir PNG: se acepta el `.txt` de textos visibles para la CI; la prueba manual del verificador en Windows usa la ventana real.

## Para consolidar al cierre
- Catálogo de diseño: vivo/listo con Problem Details; driver por pasos; fixture con base por worker.
- ADR: ADR-001 pasa a Aceptado (D-04).
