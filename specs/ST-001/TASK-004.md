# TASK-004 — La tecla Tab recorre los controles del escritorio

- **Lote:** ST-001 (BUG-010)
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-001, TASK-002
- **Riesgo:** Medio
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
Tab y Mayús+Tab mueven el foco entre los controles de Inicio, Cuentas y el formulario de alta, en el orden en que se ven. El driver de interfaz puede pulsar teclas.

## Alcance
- La ventana monta `gpui_kit::base::Root`, que asocia Tab, y la preparación de la biblioteca ocurre al crear el Shell.
- La aplicación y el driver montan la misma raíz.
- En «Remitentes», Tab pasa al siguiente control en lugar de insertar una sangría.
- El paso `press` del driver.

## Fuera de alcance
- Otros atajos de teclado y el orden de los controles.
- Cómo se ve el anillo de foco, medidas y ventanas estrechas (TASK-003).
- Un paso del driver que informe qué control tiene el foco, y `select`.

## Criterios que pone en verde
BUG-010 (`TASK-004.criteria`).

## Superficie de cambio
`specs/ST-001/TASK-004.scope`.

## Restricciones y permisos
Sin dependencias nuevas: `Root` viene en `gpui-kit`, ya declarada. La biblioteca está en `/home/phaethon/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/` (`gpui-base-0.13.0/src/root.rs`, `gpui-base-0.13.0/src/input/`, `gpui-kit-0.13.0/src/lib.rs`).

## Nota de diseño
### Causa
`gpui-base` asocia `tab` y `shift-tab` solo dentro del contexto `Root`. El cliente abre la ventana con `Shell` directamente y llama a `gpui_kit::init` recién al abrir el formulario. Los campos de texto asocian Tab a su propia sangría, y el de varias líneas la aplica.

### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `finanzas-ui/src/setup.rs`: `pub(crate) fn init_once(cx: &mut App)` | nueva | Preparar la biblioteca y las teclas del formulario una sola vez por aplicación. Recibe la guarda `InputsReady` que hoy está en `form.rs` |
| `finanzas-ui/src/shell.rs`: `pub fn root(url, token, window, cx: &mut Context<Root>) -> Root` | nueva | Crear el Shell y envolverlo en `Root` |
| `Shell::new` | existente | Llama a `init_once` antes de crear la primera vista |
| `EntityForm` | existente | Usa `init_once` y mueve el foco con Tab también desde un campo de texto |
| `akashic-desktop/src/main.rs` y `Runner::run` (`goto inicio`) | existentes | Montan la ventana con `shell::root` |
| `Runner::run`, paso `Press` | existente | Pulsar la tecla con `TestWindowExt::press` |

### Patrón
Ninguno propio: la raíz de ventana de la biblioteca (D-07).

**Campos de texto:** dos acciones privadas del formulario, siguiente y anterior, asociadas a `tab` y `shift-tab` en un contexto más específico que el de los campos (`"<contexto del formulario> > <contexto del campo>"`). El contenedor del formulario las atiende con `window.focus_next` y `window.focus_prev`. No se cambia ninguna opción de sangría: `indent_with_tab(false)` inserta un tabulador, que tampoco sirve.

**Teclas del driver:** `tab`, `shift-tab`, `enter`, `space` y `escape`. Cualquier otra sigue dando `control o tecla no disponible`, sin entrar en pánico. El paso dibuja la pantalla antes de pulsar, como los demás.

### Qué no se hace
- No se escribe un manejador global de Tab: con nada enfocado (al pulsar «Reintentar» en Inicio), `Root` ya lo resuelve.
- No se usa `gpui_kit::open_window`: el driver no podría compartir la misma construcción.
- No se cambian los `tab_stop` existentes.

### Comportamiento dinámico
| Situación | Tab | Mayús+Tab | Anillo de foco |
|---|---|---|---|
| Inicio en error, foco en «Reintentar» | «Inicio», «Cuentas», «Reintentar» | orden inverso | sí |
| Inicio conectado o conectando, sin nada enfocado | primer ítem del menú | último ítem del menú | sí |
| Cuentas con listado | «Inicio», «Cuentas», «Agregar entidad» | orden inverso | sí |
| Formulario, foco en «Nombre» | «Remitentes», «Guardar», «Cancelar» | sale hacia el menú | sí |
| Formulario, foco en «Remitentes» | «Guardar», sin cambiar lo escrito | «Nombre», sin cambiar lo escrito | sí |

No se anuncia nada nuevo. Enter en «Remitentes» sigue agregando una línea.

### Pruebas técnicas
- `shell.rs`, sobre `shell::root`: las tres primeras filas de la tabla, pulsando las teclas con `w.press`.
- `cuentas/view.rs`: las dos filas del formulario, con lo escrito sin cambios.
- `runner.rs`: `press` acepta las cinco teclas y rechaza otra sin pánico.

### Pruebas que la tarea obliga a cambiar
| Prueba | Qué cambia |
|---|---|
| `shell.rs`: `recorre_con_tab_*` | Pulsan `tab` y `shift-tab` sobre `shell::root` en lugar de llamar a `focus_next` y `focus_prev` |
| `cuentas/view.rs`: `recorre_con_tab_los_campos_y_los_botones` | Igual, sobre una raíz `Root` |
| `runner.rs` | Solo si alguna depende de que `press` no exista |

Las demás pruebas que usan `focus_next` para colocar el foco no cambian.

## Plan de commits
1. `fix(ST-001): mount the window root so Tab moves the focus` — `setup.rs`, `shell::root`, la aplicación, el driver y las pruebas del Shell.
2. `fix(ST-001): let Tab leave the entity form's text fields` — formulario y sus pruebas.
3. `feat(ST-001): press keys from the interface driver` — con su prueba.

## Validación
```
cargo test -p finanzas-ui -p finanzas-ui-driver -p akashic-desktop
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@BUG-010(?![\w-])"
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@US-002(?![\w-])"
```

## Pruebas de regresión afectadas
Todas las de interfaz (EN-001, US-001, US-002, BUG-005 y BUG-008) pasan por la raíz nueva. No cambian.

## Presupuesto
- **Producción:** 90 líneas
- **Pruebas:** 130 líneas
