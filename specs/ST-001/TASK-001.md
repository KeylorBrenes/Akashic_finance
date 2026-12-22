# TASK-001 — El driver opera cualquier control de la pantalla, sin una lista de ids

- **Lote:** ST-001 (BUG-008)
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
`click` y `fill` encuentran el control en lo que la pantalla registra. Un control nuevo de `finanzas-ui` se puede operar sin tocar el driver.

## Alcance
- Quitar `CONTROLS` y la pareja `["app-title", "api-status"]` de `runner.rs`.
- Buscar los controles y el dueño de cada texto en los elementos registrados de la ventana.
- Hacer que la prueba del control fuera de vista no dependa de la disposición del Shell.

## Fuera de alcance
- La gramática de pasos (`step.rs`), `press`, `select` y el paso `shot` con imagen.
- `finanzas-ui`: ni ids ni vistas cambian.
- El mapa de pantallas de `goto`, que sigue pulsando `nav-cuentas`.

## Criterios que pone en verde
BUG-008 (`TASK-001.criteria`).

## Superficie de cambio
`specs/ST-001/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas.

## Nota de diseño
### Piezas
| Pieza (`crates/finanzas-ui-driver/src/runner.rs`) | Nueva o existente | Responsabilidad |
|---|---|---|
| `visible` | existente | Los textos visibles, cada uno con el id de su dueño |
| `operate` | existente | Encontrar el control por id o por texto y pulsarlo o llenarlo |
| `press` | existente | Pulsar un id ya encontrado; sin cambios de comportamiento |

### Patrón
Ninguno: consultas directas a `gpui_kit::base::test_support` (D-03).

- **Control:** un elemento registrado (`test_support::snapshots`) cuyo último id es `ElementId::Name` y que tiene foco propio (`focused().is_some()`). `app-title`, `api-status` y las regiones de estado no lo tienen, así que no son controles.
- `focused()` entra en pánico si un elemento anuncia foco y no se observó su enlace. Compruébalo con el formulario de alta abierto: si algún elemento interno de los campos lo provoca, consulta `focused()` solo en los candidatos que ya coinciden por id o por texto.
- **Por id:** el control cuyo id es igual al nombre. **Por texto:** el control que contiene en su camino un texto visible igual al nombre. El id gana al texto, como hoy.
- **Dueño de un texto** (para `shot`): el id con nombre más cercano, entre los elementos registrados que contienen el texto; vacío si no hay. Los ids pasan de `&'static str` a texto propio.

### Mensajes de error
| Caso | Mensaje |
|---|---|
| Ningún control visible ni registrado coincide | `el control <nombre> no está en la pantalla` |
| El control existe pero no se ve | `el control <nombre> no está visible` |

Desaparece `control <nombre> no disponible`: sin lista, no hay diferencia entre un id desconocido y uno ausente. Los dos casos fallan de inmediato, sin agotar la espera.

### Qué no se hace
- No se crea un módulo de ids en `finanzas-ui` ni se exportan constantes (D-03).
- No se filtra por rol accesible: los marcos de los campos no lo tienen.

### Pruebas técnicas (en `runner.rs`)
- Desde Cuentas, `click nav-inicio` y `click Inicio` vuelven a Inicio.
- `click api-status` da `el control api-status no está en la pantalla`.
- El `shot` de Inicio sigue escribiendo `app-title: …` y `api-status: …`.

### Pruebas que la tarea obliga a cambiar
| Prueba | Qué cambia |
|---|---|
| `un_control_ausente_o_fuera_de_vista_falla_de_inmediato` | Hoy consigue el control oculto con una ventana de 240 px, y TASK-003 cambia esa disposición. El caso «ausente» queda igual. El caso «no visible» usa una vista mínima de la propia prueba, con un control colocado fuera de la ventana |

Las demás pruebas de `runner.rs` no cambian.

## Plan de commits
1. `test(ST-001): make the hidden control test independent of the shell layout`
2. `fix(ST-001): find the driver's controls on the screen instead of in a list` — con sus pruebas.

## Validación
```
cargo test -p finanzas-ui-driver
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@BUG-008(?![\w-])"
```

## Pruebas de regresión afectadas
Todas las de interfaz usan el driver (EN-001, US-001, US-002, BUG-005) y no cambian.

## Presupuesto
- **Producción:** 45 líneas
- **Pruebas:** 80 líneas
