# TASK-001 — Una sola prueba por variante de `HealthError` en el estado de conexión

- **Defecto:** BUG-002
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Bajo (solo pruebas)
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
El módulo `tests` de `crates/finanzas-ui/src/inicio/state.rs` comprueba cada variante de `HealthError` una sola vez, con un nombre que dice qué variante comprueba (D-01 de `BUG-002.md`).

## Alcance
- Quitar la prueba duplicada (`no_es_json` / `sin_version`) y dejar una sola para `HealthError::Body`.
- Cada prueba `failed(HealthError::<Variante>)` lleva el nombre de la variante como palabra del nombre (separada por `_`, sin importar mayúsculas), como ya hace `error_http`: por ejemplo `error_body`, `error_status`, `error_network`. Lo comprueba `specs/BUG-002/BUG-002.verify`.

## Fuera de alcance
- El código de producción de `state.rs` (`Connection`, `from_result`): no cambia.
- `crates/finanzas-ui/src/api/health.rs` y sus pruebas: siguen distinguiendo "no es JSON" de "sin versión" (regresión de EN-001).
- La prueba de propiedades `conserva_la_version`.

## Criterios que pone en verde
BUG-002 (es la última y única tarea: sin `.criteria`).

## Contexto técnico
- Identificadores en inglés por convención del proyecto: los nombres nuevos (`error_body`…) la cumplen.

## Superficie de cambio
`specs/BUG-002/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas.

## Nota de diseño
- **Piezas:** ninguna nueva. Solo el módulo `#[cfg(test)] mod tests` de `state.rs`.
- **Patrón:** ninguno.
- **Qué no se hace:** no se añade una variante a `HealthError` ni se hace que `Connection` distinga casos (D-01).
- **Pruebas que la tarea obliga a cambiar:** `no_es_json`, `sin_version`, `estado_invalido` y `conexion_rechazada` en `crates/finanzas-ui/src/inicio/state.rs`.
- **Comportamiento que el verificador comprueba:** `cargo test -p finanzas-ui` en verde con una prueba menos; `specs/BUG-002/BUG-002.verify` en verde; `git diff` sin cambios fuera del módulo `tests`.

## Plan de commits
1. `test(BUG-002): one state test per HealthError variant` — el cambio del módulo de pruebas.

## Presupuesto
Producción: 0 líneas. Pruebas: unas −4 líneas netas.
