# TASK-003 — El driver maneja el cliente sin ventana y el servicio se empaqueta en su imagen

- **Enabler:** EN-001
- **Track:** T2
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-002 (monta sus vistas)
- **Riesgo:** Alto (plataforma de prueba de GPUI)
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
1. `finanzas-ui-driver` ejecuta los pasos de `aes-probe.sh ui` sobre la vista real `inicio`, sin ventana, en Windows y en la CI de Linux, con el contrato de `plan.md` (argumentos e interactivo). Con él, AC-05 y AC-06 pasan.
2. `docker compose up` levanta el servicio con su Postgres y queda listo (AC-07, lo comprueba el workflow de la imagen).

## Alcance
- La crate `finanzas-ui-driver` y sus líneas en el `Cargo.toml` raíz y `Cargo.lock`.
- `Dockerfile`, `.dockerignore`, `compose.yaml`.

## Fuera de alcance
- Cambiar la vista `inicio` o su estado (TASK-002): el driver los usa tal cual. Si la vista no expone algo que el driver necesita, la tarea termina BLOCKED con la pregunta.
- Pantallas distintas de `inicio`; los pasos `fill`, `select` y `press` solo tienen que reconocer y rechazar con `FAIL` claro lo que no existe en la pantalla.
- El workflow de la imagen (`spec/EN-001-ci`), el despliegue en el VPS (EN-003), publicar la imagen en un registro.

## Criterios que pone en verde
Es la última tarea: todo EN-001 (AC-05 y AC-06 por primera vez; AC-07 en el workflow de la imagen).

## Contexto técnico
- ADR-001 (driver), `plan.md` (contrato del driver), `.claude/scripts/aes-probe.sh` (gramática de los pasos), `docs/architecture.md` (despliegue: variables de entorno, sin root, versión en la etiqueta).

## Superficie de cambio
`specs/EN-001/TASK-003.scope`.

## Restricciones y permisos
Dependencias autorizadas: `gpui-kit` con su feature de pruebas (en dependencias normales del driver, que es un binario de prueba), `shlex`, `proptest` (dev). Imágenes base: `rust:1.100.1-bookworm` y `debian:bookworm-slim`; `postgres:17-alpine`.

## Nota de diseño

### Piezas
| Pieza | Nueva o existente | Responsabilidad (una) |
|---|---|---|
| `finanzas-ui-driver/src/step.rs` → `Step::parse(words)` | Nueva | Convertir palabras en pasos (`goto`, `click`, `fill`, `press`, `select`, `expect`, `absent`, `wait`, `shot`) o un error de sintaxis |
| `finanzas-ui-driver/src/cli.rs` | Nueva | Leer los argumentos (`--width`, `--interactive`, pasos) |
| `finanzas-ui-driver/src/runner.rs` → `Runner` | Nueva | Ejecutar un paso sobre la ventana de prueba: montar la pantalla, buscar un elemento por id o por texto visible, hacer clic, esperar textos, escribir la captura |
| `finanzas-ui-driver/src/main.rs` | Nueva | Unir CLI y `Runner`, imprimir `ok`/`FAIL` por paso, devolver el código de salida |
| `Dockerfile` | Nueva | Imagen multi-etapa de `finanzas-server`: compila `-p finanzas-server --release --locked`; final `debian:bookworm-slim` con usuario sin root (uid 10001), `EXPOSE 5080`, `FINANZAS_BIND=0.0.0.0:5080`, etiqueta `org.opencontainers.image.version` desde un `ARG VERSION` |
| `.dockerignore` | Nueva | Dejar fuera `target/`, `.aes/`, `context/`, `tests/`, `.git/` |
| `compose.yaml` | Nueva | Desarrollo: `db` (`postgres:17-alpine`, volumen con nombre, `healthcheck` con `pg_isready`) y `finanzas` (construye la imagen, `image: akashic-finanzas:${FINANZAS_TAG:-dev}`, `depends_on: db: condition: service_healthy`, `DATABASE_URL` hacia `db`, clave desde `${POSTGRES_PASSWORD:-finanzas}`, puerto `5080:5080`) |

### Patrón (nivel 2)
- **Ninguno.** Un solo ejecutor de pasos sobre una sola pantalla; el mapa de pantallas (`goto`) es un `match` con un brazo (`inicio`) que crece con cada pantalla.

### Qué no se hace
- No se crea un trait de "backend de UI" para cambiar de plataforma: una sola implementación (la plataforma de prueba de GPUI).
- No se reimplementa la lógica de la vista en el driver: monta `InicioView` de `finanzas-ui` y lee lo que pinta.
- No se agrega `HEALTHCHECK` a la imagen (la imagen final no trae curl; el orquestador consulta `/api/ready`).
- No se publica la imagen ni se usa la etiqueta `latest`.
- No hay migraciones dentro del `Dockerfile`: el servidor las aplica al estar listo (TASK-001).

### Nivel 1 donde no es obvio
- **Esperas:** `expect`/`absent` sondean la vista cada 50 ms, corriendo el ejecutor de la plataforma de prueba (`run_until_parked`) entre intentos, hasta `AES_EXPECT_TIMEOUT` (5000 ms por defecto). El reloj es la plataforma de prueba; ningún `sleep` real fuera de `wait <ms>`.
- **E/S real:** el HTTP de la vista va a la API real; la plataforma de prueba tiene que dejar correr el ejecutor de fondo. Si no lo permite, la tarea termina BLOCKED (D-04).
- **`shot <nombre>`:** escribe en `std::env::temp_dir()/finanzas-ui-driver/<nombre>.png` si la plataforma de prueba produce píxeles; si no, `<nombre>.txt` con los textos visibles en orden y sus ids. Imprime la ruta.
- **`click <x>`:** busca primero un elemento con id `x`; si no, uno cuyo texto visible sea exactamente `x`.

### Pruebas técnicas (presupuesto ≈ 160 líneas)
- `step.rs`: cada paso válido; paso desconocido; argumento faltante. **Propiedad:** `parse` nunca entra en pánico con cualquier lista de palabras.
- `cli.rs`: modo argumentos e interactivo; `--width` inválido.
- `runner.rs` (con un servidor HTTP de prueba local en un hilo, como en TASK-002): `goto inicio` + `expect "Conectado a la API · versión 9.9.9"`; con el puerto cerrado, `expect "No pude conectar"`, luego abrir el servidor y `click Reintentar` + `expect "Conectado"`; `goto nada` da `FAIL`.
- El `Dockerfile` y `compose.yaml` no tienen pruebas en Rust: los comprueba el workflow de la imagen y la prueba manual (`docker compose up -d --wait` y `GET /api/ready` → 200).

### Plan de commits
1. `feat(EN-001): driver step parsing and CLI` + sus pruebas.
2. `feat(EN-001): headless runner for the inicio screen` + sus pruebas (aquí AC-05 y AC-06 pasan).
3. `feat(EN-001): service image and development compose` — `Dockerfile`, `.dockerignore`, `compose.yaml`.

### ¿Cambia el catálogo de diseño?
Sí, al cierre: el driver por pasos y su mapa de pantallas; la imagen sin root con versión en la etiqueta.

## Comandos de validación exactos
```
cargo test -p finanzas-ui-driver --locked
cargo build --workspace --locked
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@EN-001(?![\w-])"
docker compose up -d --build --wait && curl -fsS http://localhost:5080/api/ready && docker compose down -v
```

## Pruebas de regresión afectadas
| Archivo | ¿Cambia? | Por qué |
|---|---|---|
| Pruebas de TASK-001 y TASK-002 | No | No toca sus crates |

## Presupuesto
- **Presupuesto de producción:** 230
- **Presupuesto de pruebas:** 160

## Condición de cierre
`bash ci/validate.sh` y toda la aceptación `@EN-001` en verde; la imagen se construye y `compose` queda listo.
