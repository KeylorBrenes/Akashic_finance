# TASK-001 — El servicio responde vivo y listo, publica su contrato y se recupera solo de la base

- **Enabler:** EN-001
- **Track:** T2
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** ninguna
- **Riesgo:** Medio
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
El binario `finanzas-server` arranca con `DATABASE_URL` y `FINANZAS_BIND`, responde `GET /api/health`, `GET /api/ready` y `GET /api/openapi.json` según el contrato de `plan.md`, y si la base no está sigue vivo y se recupera en la siguiente consulta de listo.

## Alcance
- El workspace de Cargo y su configuración (toolchain, formato).
- Las crates `finanzas-contract`, `finanzas-store`, `finanzas-api` y `finanzas-server`.
- La carpeta `migrations/` (vacía de migraciones, con su README).

## Fuera de alcance
- El cliente, el driver y las crates `akashic-*`, `finanzas-ui*` (TASK-002 y TASK-003).
- `Dockerfile`, `compose.yaml` (TASK-003).
- Token y autenticación (US-001); tablas (D-07); el worker, `finanzas-domain` y `finanzas-parsers` (llegan con su historia).
- `ci/`, `.github/`, `tests/acceptance/` (protegidos).

## Criterios que pone en verde
AC-01, AC-02, AC-03, AC-04 (`TASK-001.criteria`).

## Contexto técnico
- ADR-001 (Axum + Tokio, utoipa, SQLx, tracing), `docs/architecture.md` (vivo/listo, apagado limpio, registros a stdout, configuración por entorno), `plan.md` (contrato y fixture).
- Perfil, *Feedback speed*: reglas 7, 8, 10, 11, 15.

## Superficie de cambio
`specs/EN-001/TASK-001.scope`.

## Restricciones y permisos
Dependencias autorizadas (versión fija en `Cargo.lock`): `axum`, `tokio`, `tower` (dev), `serde`, `serde_json`, `utoipa` (5.x, OpenAPI 3.1), `sqlx` (postgres, runtime tokio, rustls, migrate; sin `macros` de consultas verificadas todavía), `tracing`, `tracing-subscriber` (json, env-filter), `thiserror`, `proptest` (dev). Ninguna otra sin preguntar.

## Nota de diseño

### Piezas
| Pieza | Nueva o existente | Responsabilidad (una) |
|---|---|---|
| `Cargo.toml` (raíz) | Nueva | Declarar el workspace (`resolver = "3"`, `crates/*`) y las versiones comunes en `[workspace.dependencies]` |
| `rust-toolchain.toml` | Nueva | Fijar Rust 1.100.1 con `clippy` y `rustfmt` |
| `rustfmt.toml`, `.editorconfig` | Nuevas | Ancho 100, LF, UTF-8 (regla 8) |
| `.gitignore` | Nueva | Ignorar `target/` |
| `migrations/README.md` | Nueva | Explicar que las migraciones llevan versión de fecha y hora (`sqlx migrate add`) |
| `finanzas-contract/src/lib.rs` | Nueva | Tipos del contrato: `HealthResponse { status, version }`, `ReadyResponse { status }`, `Problem { type, title, status, detail }` con `serde`; `utoipa::ToSchema` solo con la feature `openapi` |
| `finanzas-store/src/database.rs` → `Database` | Nueva | Conocer si la base está lista: conectar (máx. 2 s), aplicar migraciones (`sqlx::migrate!("../../migrations")`) y comprobar con `SELECT 1`; guarda el pool una vez conectado |
| `finanzas-api/src/lib.rs` → `router(state)` | Nueva | Armar las rutas, el fallback 404 y el 405 con Problem Details |
| `finanzas-api/src/health.rs` | Nueva | Handlers `health` y `ready` |
| `finanzas-api/src/openapi.rs` | Nueva | Documento OpenAPI (`#[derive(OpenApi)]`) y su handler |
| `finanzas-api/src/problem.rs` | Nueva | Convertir un `Problem` en respuesta `application/problem+json` con su estado |
| `finanzas-server/src/config.rs` → `Config::from_lookup` | Nueva | Leer `FINANZAS_BIND` y `DATABASE_URL` de una función de búsqueda (pura, sin `std::env` dentro) |
| `finanzas-server/src/main.rs` | Nueva | Registros JSON a stdout, leer la configuración del entorno, un primer intento de base (solo registra si falla), servir con apagado limpio (SIGTERM y Ctrl-C) |

### Patrón (nivel 2)
- **Ninguno.** Hay una sola base y un solo servidor. `AppState { db: Database, version: &'static str }` concreto, sin trait de "sonda de salud": las pruebas del 503 usan una `DATABASE_URL` inalcanzable real (`127.0.0.1:1`).

### Qué no se hace
- No se crea un trait sobre `Database` ni un repositorio genérico: una sola implementación.
- No hay reintento en segundo plano ni temporizador: el reintento ocurre en cada consulta de listo (D-05; el tiempo no es una entrada aquí).
- No se agregan tablas ni una migración de prueba (D-07). No se usan las macros `query!` todavía.
- `finanzas-contract` no depende de `axum` ni de `sqlx`; `utoipa` solo detrás de la feature `openapi`, que activa `finanzas-api` (el cliente no la compila).
- No se crean `finanzas-domain`, `finanzas-worker` ni `finanzas-parsers`.
- `main.rs` no contiene lógica probable: todo lo que decide está en `config.rs`, `finanzas-api` o `Database`.
- No se expone el texto de error de SQLx en la respuesta 503 (solo en el registro).

### Pruebas que la tarea obliga a cambiar
Ninguna: no hay pruebas en el repositorio.

### Nivel 1 donde no es obvio
- **Borde:** las variables de entorno se validan en `Config::from_lookup` y se convierten a `SocketAddr` y `String`; un `FINANZAS_BIND` inválido o una `DATABASE_URL` ausente es `Err(ConfigError)` con mensaje en español, y `main` sale con código 2.
- **Datos:** el único acceso a la base es `Database` en `finanzas-store`. `Database::new(url)` no conecta; `Database::check(&self) -> Result<(), DbError>` conecta si no hay pool (2 s), migra, y luego `SELECT 1` con `acquire_timeout` de 2 s. Bajo un `tokio::sync::Mutex` para que dos consultas simultáneas no migren dos veces.
- **Versión:** `finanzas-server` pasa `env!("CARGO_PKG_VERSION")` al estado; la API no conoce su propia versión.

### Bordes de la API
| Ruta o prefijo | Método no admitido | Ruta desconocida y barra final | Cuerpo de error | Qué lo cubre |
|---|---|---|---|---|
| `/api/health`, `/api/ready`, `/api/openapi.json` | 405, `Problem` `title: "Método no permitido"`, cabecera `Allow` | `/api/health/` → 404 | `Problem` `title: "No encontrado"`, `status` igual al HTTP, `type: "about:blank"` | `Router::fallback` y `method_not_allowed_fallback` |
| Cualquier otra ruta (también fuera de `/api/`) | — | 404 | igual | `Router::fallback` |

### Pruebas técnicas (presupuesto ≈ 220 líneas)
- `config.rs`: valores por defecto; `FINANZAS_BIND` inválido; `DATABASE_URL` ausente. **Propiedad** (`proptest`): `from_lookup` nunca entra en pánico con cualquier cadena en `FINANZAS_BIND`, y toda `SocketAddr` válida hace ida y vuelta.
- `finanzas-server` (D-09): el estado que arma `main` lleva `env!("CARGO_PKG_VERSION")` del paquete `finanzas-server`, y `GET /api/health` responde exactamente esa versión (prueba con el router armado por la misma función que usa `main`).
- `finanzas-contract`: ida y vuelta JSON de los tres tipos; el campo se serializa como `type`.
- `finanzas-api` (con `tower::ServiceExt::oneshot`): health 200 con la versión dada; ready 503 con `application/problem+json` y el cuerpo exacto del contrato contra `127.0.0.1:1`; ready 200 contra una base real; openapi 200 con `openapi` `3.1.*` y las dos rutas; 404 en `/api/health/` y `/nada`; 405 en `POST /api/health`.
- `finanzas-store`: `check` falla sin base y tiene éxito después de crear la base, sin otro `Database` (la recuperación de AC-03); dos `check` simultáneos no fallan.
- Las pruebas con base real usan el ayudante `crates/finanzas-store/tests/common/mod.rs` (y su gemelo de API importado por ruta, no copiado): asegura un Postgres en `localhost:55432` (usuario y clave `finanzas`; si no responde, `docker run -d --name akashic-finanzas-acceptance-pg -p 55432:5432 postgres:17-alpine` con `POSTGRES_USER`/`POSTGRES_PASSWORD`) y crea una base de nombre único por prueba. Nunca cuenta migraciones (regla 11).

### Plan de commits
1. `chore(EN-001): Cargo workspace, toolchain and formatting` — raíz del workspace, `.gitignore`, `.editorconfig`, `rustfmt.toml`, `migrations/README.md`.
2. `feat(EN-001): API contract types` — `finanzas-contract` y sus pruebas.
3. `feat(EN-001): database readiness with migrations` — `finanzas-store` y sus pruebas.
4. `feat(EN-001): health, readiness and OpenAPI routes` — `finanzas-api` y sus pruebas.
5. `feat(EN-001): finanzas-server binary` — configuración, registros, apagado limpio y sus pruebas.

### ¿Cambia el catálogo de diseño?
Sí, al cierre: vivo/listo con reintento en la consulta de listo; Problem Details en fallback y 405; `utoipa` detrás de una feature del contrato.

## Comandos de validación exactos
```
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings && cargo fmt --all --check
cargo build --workspace --locked
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@EN-001-AC-0[1-4](?![\w-])"
```

## Pruebas de regresión afectadas
| Archivo | ¿Cambia? | Por qué |
|---|---|---|
| — | — | No hay pruebas previas |

## Presupuesto
- **Presupuesto de producción:** 280
- **Presupuesto de pruebas:** 220

## Condición de cierre
`bash ci/validate.sh` en verde y las pruebas `@EN-001-AC-01` a `@EN-001-AC-04` en verde contra el binario construido.
