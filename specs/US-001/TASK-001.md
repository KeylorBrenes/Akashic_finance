# TASK-001 — El servicio exige el token del cliente y dice de quién es

- **Historia:** US-001
- **Track:** T3
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** ninguna
- **Riesgo:** Alto (es la puerta de todos los datos)
- **Ciclos FAIL acumulados:** 0
- **Presupuesto de producción:** 140
- **Presupuesto de pruebas:** 160 (estimado)
- **Dependencias nuevas autorizadas:** `subtle` (comparación en tiempo constante)

## Objetivo y resultado esperado
Todas las rutas del servicio, salvo `GET /api/health` y `GET /api/ready`, exigen `Authorization: Bearer <FINANZAS_DESKTOP_TOKEN>`; sin él responden el 401 del contrato de `plan.md`. `GET /api/session` dice a qué consumidor pertenece el token. El servicio no arranca sin token o con uno de menos de 32 caracteres.

## Alcance
- `finanzas-server`: el token en `Config`, el error de arranque y el `AppState` nuevo.
- `finanzas-api`: la capa de autenticación, la ruta de sesión, el 401 y el OpenAPI con `/api/session` y el esquema `bearer`.
- `finanzas-contract`: `SessionResponse`.
- `compose.yaml`: pasar `FINANZAS_DESKTOP_TOKEN`.

## Fuera de alcance
- El cliente (TASK-002). Los workflows y `.claude/aes.env` (PR `spec/US-001-ci`, del orquestador).

## Piezas
| Pieza | Nueva o existente | Responsabilidad (una) |
|---|---|---|
| `finanzas-server/src/config.rs` `Config::desktop_token` y `ConfigError::{Token, ShortToken}` | existente | Leer y validar el token del entorno |
| `finanzas-server/src/main.rs` `application` | existente | Pasar el token al `AppState` |
| `finanzas-api/src/lib.rs` `AppState::desktop_token: String` y `router` | existente | Montar la capa sobre todo el router (rutas y fallbacks) |
| `finanzas-api/src/auth.rs` `require_token` (middleware `axum::middleware::from_fn_with_state`) | nueva | Dejar pasar una petición solo si su ruta es abierta o su token es el del cliente |
| `finanzas-api/src/auth.rs` `Consumer` (extensión de la petición, `&'static str`) | nueva | Llevar a los handlers el consumidor autenticado |
| `finanzas-api/src/session.rs` `session` | nueva | Responder el consumidor de la petición |
| `finanzas-api/src/problem.rs` `unauthorized` | existente | El Problem 401 con `WWW-Authenticate: Bearer` |
| `finanzas-api/src/openapi.rs` | existente | Publicar `/api/session` (con `#[utoipa::path]`: respuesta 200 `application/json` con el esquema `SessionResponse` y 401 con `Problem`) y el esquema de seguridad `bearer` (`type: http`, `scheme: bearer`, por un `utoipa::Modify`) |
| `finanzas-contract` `SessionResponse { consumer: String }` | nueva | El cuerpo de la sesión |
| `compose.yaml` | existente | `FINANZAS_DESKTOP_TOKEN: ${FINANZAS_DESKTOP_TOKEN:?Falta FINANZAS_DESKTOP_TOKEN en .env}` en el servicio `finanzas` |

## Patrón (nivel 2)
- **Usado:** middleware de Axum sobre todo el router con una **lista explícita de rutas abiertas** (`OPEN: [&str; 2] = ["/api/health", "/api/ready"]`, comparación exacta de la ruta, cualquier método). Razón presente: D-01 exige que toda ruta futura nazca protegida; un extractor por handler la dejaría abierta al olvidarlo.

## Lo que no se hace
- No se crea una tabla ni una lista de consumidores, ni permisos: hay uno solo (`"escritorio"`); EN-002 trae el segundo.
- No se guarda una huella del token (fuera de alcance de la historia).
- No se limita la tasa de intentos ni se bloquean direcciones.
- No se usa `route_layer`: dejaría sin proteger el fallback (una ruta inexistente respondería 404 sin token y revelaría qué rutas existen).
- No se recorta ni se normaliza el token: se compara byte a byte tal como está en la variable.
- No se toca `health.rs`.

## Nivel 1 donde no es obvio
- **Validación de la configuración** en `Config::from_lookup` (función pura, ya probada con propiedades). Orden de los errores: `Bind`, `Database`, `Token`, `ShortToken`. Longitud: `token.chars().count() >= 32`. Mensajes exactos: `Falta la variable FINANZAS_DESKTOP_TOKEN` y `FINANZAS_DESKTOP_TOKEN debe tener al menos 32 caracteres`; el `Display` nunca incluye el valor. `main` ya los imprime por `stderr` y sale con 2.
- **Lectura de la cabecera** en `require_token`: `Authorization` debe ser exactamente `Bearer ` + token (esquema sensible a mayúsculas como lo escribe el cliente; cualquier otra forma, cabecera no UTF-8 o repetida = rechazo). Comparación: `subtle::ConstantTimeEq` sobre los bytes (`ct_eq`); una longitud distinta es rechazo (revelar la longitud es aceptable).
- **Rechazo:** una línea `tracing::warn!(path = %request.uri().path(), "token rechazado")`; nunca la cabecera ni el token. La respuesta es `problem::unauthorized()`, idéntica en todos los casos (D-05).
- **Aceptación:** `request.extensions_mut().insert(Consumer("escritorio"))` y `next.run(request)`. `session` lee `Extension<Consumer>` y responde `200 {"consumer":"escritorio"}` (`application/json`).

## Bordes de la API
| Ruta o prefijo | Método no permitido | Ruta desconocida y barra final | Cuerpo de error | Qué lo cubre |
|---|---|---|---|---|
| `/api/health`, `/api/ready` (abiertas) | 405 Problem, sin token (la ruta es abierta para cualquier método) | `/api/health/` no es abierta: 401 sin token, 404 con token | el Problem existente | `require_token` + `method_not_allowed_fallback` |
| `/api/session`, `/api/openapi.json` (protegidas) | 401 sin token; 405 Problem con token | `/api/session/`: 401 sin token, 404 con token | 401 del contrato (`plan.md`) | `require_token` (`Router::layer`, también sobre los fallbacks) |
| cualquier otra | — | 401 sin token, 404 con token | idem | idem |

La capa va **después** de `.fallback(...)` y `.method_not_allowed_fallback(...)`, con `.layer(...)`, para que corra también en ellos; una prueba técnica lo comprueba (`GET /nada` sin token → 401).

## Pruebas que la tarea obliga a cambiar
| Prueba | Por qué cambia | En la superficie |
|---|---|---|
| `finanzas-api/tests/routes.rs` (`request`, `publica_ambas_consultas`, `errores_de_ruta_y_metodo`) | `AppState` gana el token; `openapi.json`, `/nada` y `/api/health/` ahora exigen el token para dar 200/404 | sí |
| `finanzas-server/src/config.rs` (pruebas) | el ayudante `config()` debe dar un token válido; nuevas filas para falta y longitud | sí |
| `finanzas-server/src/main.rs` (`vivo_devuelve_la_version_del_servidor`) | `application` recibe el token | sí |
| `tests/acceptance/EN-001.spec.ts` AC-04 | la descripción de la API exige token: la cambia QA en el PR de la historia (el fixture envía el token) | no (QA) |

## Pruebas técnicas pedidas
- `config.rs`: falta el token → `Token`; 31 caracteres → `ShortToken`; 32 → acepta; **propiedad** (`proptest`): para cualquier cadena, se acepta si y solo si `chars().count() >= 32`, y el `Display` del error nunca contiene la cadena.
- `routes.rs`: tabla (método, ruta, cabecera, estado): sin cabecera / `Bearer malo` / `Basic <token>` / `bearer <token>` / el token correcto, sobre `/api/openapi.json`, `/api/session`, `/nada`, `/api/health/`; `/api/health` y `/api/ready` sin cabecera siguen como antes; `POST /api/health` sin token → 405. El 401 trae el cuerpo exacto, `application/problem+json` y `WWW-Authenticate: Bearer`. `/api/session` con token → `{"consumer":"escritorio"}`. El OpenAPI trae `paths["/api/session"].get` y `components.securitySchemes.bearer`.
- **Propiedad**: para cualquier cabecera distinta de `Bearer <token>`, la respuesta de `/api/session` es el mismo 401.
- Un registro: con `tracing_subscriber` de prueba (o `tracing-test`, si ya está en el workspace; si no, no se agrega) se comprueba que la línea de rechazo no contiene el token enviado. Si no hay forma sin dependencia nueva, lo cubre la aceptación (AC-02) y la nota lo acepta.

## Plan de commits
1. `feat(US-001): el servicio exige FINANZAS_DESKTOP_TOKEN al arrancar` — `config.rs`, `main.rs`, `compose.yaml` y sus pruebas (AC-05).
2. `feat(US-001): solo vivo y listo responden sin token` — `auth.rs`, `problem.rs`, `lib.rs`, `routes.rs` (AC-01, AC-02, AC-04).
3. `feat(US-001): la sesión dice a quién pertenece el token` — `SessionResponse`, `session.rs`, `openapi.rs` y sus pruebas (AC-03).

Cada commit compila solo: el 1 agrega el campo a `AppState` con su uso en `main.rs`.

## ¿Cambia el catálogo de diseño?
Sí: "autenticación por capa sobre todo el router con lista explícita de rutas abiertas" y "no `route_layer`".
