# TASK-002 — El foco llega a «Reintentar» y al campo que la API señala

- **Lote:** ST-001 (BUG-007)
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
«Reintentar» de Inicio es parada de Tab. El 422 de entidades dice en `field` qué campo corregir, y el formulario enfoca ese campo sin leer el mensaje.

## Alcance
- `field` opcional en `Problem` y en el 422 de `POST /api/entities`, según la tabla de `specs/ST-001/plan.md`.
- El cliente elige el foco con `field`.
- `tab_stop(true)` en `retry` de Inicio.

## Fuera de alcance
- Textos, `type`, `title`, `status` y orden de validación: no cambian.
- `field` en otros errores. Un 409 sigue enfocando los remitentes por su código.
- Marcar visualmente el campo con error.
- Que la tecla Tab mueva el foco: hoy no lo hace en ninguna pantalla (BUG-010, TASK-004). Aquí se comprueba el orden de las paradas con `focus_next` y `focus_prev`.
- Medidas y ventanas estrechas (TASK-003) y el driver (TASK-001).

## Criterios que pone en verde
BUG-007 (`TASK-002.criteria`).

## Superficie de cambio
`specs/ST-001/TASK-002.scope`.

## Restricciones y permisos
Sin dependencias nuevas ni migraciones.

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `finanzas-contract::Problem::field: Option<String>` | nueva | Llevar el nombre del campo de la petición que hay que corregir. Ausente en el JSON si es `None`; opcional al leerlo |
| `finanzas-api/src/entities.rs`: error de `validate` | existente | Pasa de `String` a un tipo privado con `field: &'static str` y `detail: String` |
| `finanzas-api/src/problem.rs` | existente | Una función más para un problema con `field`. `response` conserva su firma y sus llamadas |
| `finanzas-ui/src/api/entities.rs`: `EntityError::Invalid` | existente | Lleva `detail` y `field` |
| `finanzas-ui/src/cuentas/state.rs`: `failure` | existente | Traducir `field` a `Field` |
| `finanzas-ui/src/inicio/view.rs`: `retry` | existente | `cx.focus_handle().tab_stop(true)` |

### Patrón
Ninguno: un dato opcional en el contrato (D-02).

`CreateEntityError::NoSenders`, que llega del almacén, también lleva `field: "senders"`.

`texts::NAME_REQUIRED` queda sin uso en producción: se borra, y las pruebas usan un texto literal.

### Qué no se hace
- No se crea un `enum` de campos en el contrato: `Problem` es común a todas las rutas y cada una tiene los suyos.
- No se agrega validación en el cliente.
- No se devuelve una lista de errores: la API informa uno por vez, como hoy.

### Bordes de la API
No hay rutas nuevas. `field` no aparece, ni como `null`, en 400, 401, 404, 405, 409 y 503.

### Comportamiento dinámico
| Transición | Foco | Anuncio | Anillo de foco |
|---|---|---|---|
| 422 con `field: "name"` | «Nombre» | `detail` en `entidad-estado`, como hoy | sí |
| 422 con `field: "senders"` | «Remitentes» | igual | sí |
| 422 sin `field` o con otro valor | «Guardar» | igual | sí |
| 409 | «Remitentes» | igual | sí |
| Inicio en error, siguiente parada después de «Cuentas» del menú | «Reintentar» de Inicio | — | sí, el que ya tiene |

### Pruebas técnicas
- Contrato: ida y vuelta de `Problem` con y sin `field`; sin `field`, el JSON no tiene esa clave, y un JSON que no la trae se lee como `None`.
- API (`tests/routes.rs`): `field` en cada 422 y ausente en el 409.
- `cuentas/state.rs`: las cuatro primeras filas de la tabla, con un `detail` que no sea el texto actual de la API.
- `shell.rs`: con Inicio en error, Tab y Shift+Tab recorren `nav-inicio`, `nav-cuentas` y `retry`, como la prueba que ya existe para Cuentas.

### Pruebas que la tarea obliga a cambiar
| Prueba | Qué cambia |
|---|---|
| `finanzas-contract/tests/json.rs` | `Problem` tiene un campo más |
| `finanzas-api/tests/routes.rs` | Los casos del 422 comprueban también `field` |
| `finanzas-api/src/entities.rs` (pruebas) | Solo si el tipo del error de `validate` lo exige |
| `finanzas-ui/src/api/entities.rs`: `registra_entidad_y_decodifica_problemas` | Forma de `EntityError::Invalid` |
| `finanzas-ui/src/cuentas/state.rs`: `transiciones_del_envio` | Forma de `EntityError::Invalid` y `field` |
| `finanzas-ui/src/cuentas/texts.rs`: `mensajes_del_formulario` | Forma de `EntityError::Invalid` |
| `finanzas-ui/src/cuentas/view.rs`: `conserva_lo_escrito_y_enfoca_el_campo_segun_el_error` | Los 422 simulados traen `field`. En `view.rs` solo cambian las pruebas |

`runner.rs` del driver simula un 422 sin `field`: no comprueba el foco y no cambia.

## Plan de commits
1. `fix(ST-001): name the field to correct in the entity 422` — contrato y API, con sus pruebas.
2. `fix(ST-001): focus the field the API names` — cliente, con sus pruebas.
3. `fix(ST-001): make the home retry button a tab stop` — con su prueba.

## Validación
```
cargo test -p finanzas-contract -p finanzas-api -p finanzas-ui
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash specs/ST-001/BUG-007.verify
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@BUG-007(?![\w-])"
```

## Pruebas de regresión afectadas
`US-002.spec.ts` compara el 422 con `toMatchObject`: admite el dato nuevo y no cambia.

## Presupuesto
- **Producción:** 60 líneas
- **Pruebas:** 110 líneas
