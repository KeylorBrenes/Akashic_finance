# TASK-001 — Un solo cliente HTTP para todas las consultas del escritorio

- **Defecto:** BUG-005
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
`fetch_health`, `fetch_session`, `entities::list` y `entities::create` usan el mismo `reqwest::blocking::Client`, creado una sola vez por proceso, así que las consultas reutilizan conexiones y no levantan un hilo cada una.

## Alcance
- Un módulo nuevo, `api/client.rs`, que crea y entrega el cliente compartido.
- Las tres piezas de `api/` lo usan en lugar de construir el suyo.
- Quitar `#[allow(dead_code)]` y su comentario de `entities::create`.

## Fuera de alcance
- Las vistas, el Shell, el driver y `check.rs`: las firmas de `api/` no cambian.
- El tiempo máximo de 3 s, la política de redirecciones y la lectura del token en cada consulta: quedan igual.
- Reintentos automáticos (D-02 de EN-001), ajustes del pool de conexiones y unificar los tipos de error.
- Reescribir los ayudantes de prueba de `api/health.rs`.

## Criterios que pone en verde
AC-01 y AC-02 (es la última y única tarea: sin `.criteria`).

## Superficie de cambio
`specs/BUG-005/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas: `reqwest` ya está y `std::sync::OnceLock` es de la biblioteca estándar.

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `api/client.rs`: `pub(super) fn client() -> reqwest::Result<&'static Client>` | nueva | Entregar el cliente del proceso, creado en el primer uso |
| `lib.rs` | existente | Declarar `mod client;` dentro de `api` |
| `fetch_health`, `fetch_session`, `entities::send` | existentes | Hacer su consulta con `client()` |

### Patrón
Ninguno: un `static OnceLock<Client>` privado del módulo (D-01). Si ya hay cliente, lo devuelve; si no, lo construye con la configuración de hoy (`timeout` de 3 s, `Policy::none()`) y lo guarda con `get_or_init`. **Un fallo al construir no se guarda**: se devuelve como error, cada función lo convierte en su `Network` como hoy, y la consulta siguiente lo vuelve a intentar. Por eso no sirve un `LazyLock<Result<…>>`. Si dos hilos lo construyen a la vez la primera vez, queda uno y el otro se descarta: es correcto y no necesita candado.

### Qué no se hace
- No se pasa el cliente por parámetro ni se crea un trait de cliente HTTP (catálogo, "Decidido no usar").
- No se guarda el token en el cliente (ni `default_headers`): el token se lee y se envía en cada consulta (US-001).
- No se configura el pool (`pool_idle_timeout`, `pool_max_idle_per_host`): los valores de fábrica bastan.

### Pruebas técnicas
- En `api/client.rs`: dos llamadas a `client()` devuelven el mismo cliente (`std::ptr::eq`).
- La reutilización real de conexiones la comprueba la aceptación (`@BUG-005-AC-01`). No se escribe otra prueba de tiempos ni de conexiones en Rust.

### Pruebas que la tarea obliga a cambiar
Ninguna. Las de `api/`, `inicio/`, `cuentas/` y `shell.rs` usan un servidor local que responde `Connection: close` en un puerto propio, así que el pool compartido no conserva ninguna de sus conexiones entre pruebas.

### Comportamiento que el verificador comprueba
- `grep -rn 'Client::builder\|Client::new' crates/finanzas-ui/src` da una sola coincidencia, en `api/client.rs`.
- Tras apagar y volver a levantar el servicio con el cliente abierto, «Reintentar» funciona (la conexión guardada quedó muerta y se abre otra).
- El token cambiado entre dos consultas se usa en la segunda.

## Plan de commits
1. `fix(BUG-005): share one HTTP client across the desktop queries` — `client.rs`, su prueba y las tres piezas que lo usan.
2. `struct(BUG-005): drop the stale dead_code allowance` — `entities::create`.

## Validación
```
cargo test -p finanzas-ui
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash specs/BUG-005/BUG-005-AC-02.verify
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@BUG-005(?![\w-])"
```

## Pruebas de regresión afectadas
`US-001.spec.ts` y `US-002.spec.ts` pasan por estas funciones y no cambian.

## Presupuesto
- **Producción:** 30 líneas
- **Pruebas:** 10 líneas
