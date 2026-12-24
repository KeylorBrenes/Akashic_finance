# US-003 / TASK-002 — Ver las cuentas y la lista para elegir

- **Depends on:** TASK-001
- **Track:** T2
- **Nivel de modelo:** estándar
- **Production budget:** 300
- **Test budget:** 320
- **Datos del rol:** entidades y cuentas sintéticas en servidores falsos.

Contrato: `plan.md` («Contrato de escritorio y driver»). Capturas: las rutas absolutas del plan.

## Piezas

| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `finanzas-ui/src/api/entities.rs`: `EntityError` → `ApiError`, `send` recibe la ruta | existente | Error y envío que comparten entidades y cuentas |
| `finanzas-ui/src/api/accounts.rs`: `list`, `load` | nueva | Consultar cuentas; `load` arma `Book { entities, accounts }` |
| `finanzas-ui/src/cuentas/state.rs`: `Listing::Loaded(Book)`, `Listing::Failed(Source, ApiError)`, `rows(&Book) -> Vec<Row>` | existente | Decidir qué filas se ven (función pura) |
| `finanzas-ui/src/cuentas/table.rs` | nueva | Dibujar las filas ya decididas |
| `finanzas-ui/src/cuentas/texts.rs` | existente | Encabezados, nombres de tipo y mensaje de error de cuentas |
| `akashic-ui/src/selector.rs`: `Selector`, `Choice` | nueva | Lista para elegir una opción |
| `akashic-ui/src/metrics.rs` | existente | Ancho mínimo de la tabla y alto máximo de la lista |
| `finanzas-ui-driver/src/runner.rs`: `Select`, `up`, `down` | existente | Elegir una opción por su texto |

**Consulta.** `load` pide primero las entidades y después las cuentas, en el mismo hilo de fondo. **Si no hay entidades, no pide las cuentas** (no puede haberlas). Si una consulta falla, no sigue. `Source` dice cuál falló, para el mensaje: el de entidades no cambia; el de cuentas es «No pude cargar las cuentas. Intentá de nuevo.». Los errores de token conservan sus textos.

**Filas.** `rows` recorre las entidades en su orden y, dentro, sus cuentas en el orden recibido. Una entidad sin cuentas da una fila con «—» en alias, tipo, moneda, últimos 4 y buzón. `last4` y `mailbox` nulos también dan «—». Un `kind` desconocido se muestra tal cual. Una cuenta de una entidad que no vino en la lista (creada entre las dos consultas) no se muestra hasta la siguiente carga.

**Tabla.** Siete columnas con ancho proporcional; Buzón y Remitentes son las más anchas. El texto largo baja de línea dentro de su celda. La tabla tiene un ancho mínimo (`ACCOUNTS_TABLE_WIDTH`, 900) dentro de un contenedor con id `cuentas-tabla` y desplazamiento horizontal: a 1280 px no hace falta desplazar; en ventanas angostas se desplaza la tabla y no la página.

La aceptación lee la tabla del texto que deja `shot` (D-16): cada celda es **un solo** texto, los siete encabezados van seguidos y en orden, y no se dibuja nada después de la última fila. Cinco cuentas con alias y direcciones de unos 25 a 35 caracteres deben caber a 1280 × 800.

**Botones.** El botón «Agregar cuenta» llega con TASK-003. Aquí «Agregar entidad» no cambia.

## Selector (`akashic-ui`)

Vive en `akashic-ui` porque lo van a usar también el alta de movimientos, las categorías y la moneda (US-006, US-007 y US-009). `Selector` es una entidad de GPUI con `new(id, label, placeholder, choices, cx)`, `value() -> Option<&str>`, `focus(window, cx)` y su `Render`. `Choice { value, label, detail: Option<String> }`.

Se construye sobre `gpui_kit::base::Select`. **Comprobado en un prototipo; seguir esto al pie:**
- **El foco se queda siempre en el campo.** No usar `content_focus_handle`: al confirmar, `Select` devuelve el foco a la lista ya cerrada y el teclado queda atrapado.
- `SelectUp` y `SelectDown` (`gpui_kit::base::actions`) se atienden en un `div` que **envuelve** al `Select`: él los propaga. El manejador captura si la lista estaba abierta al dibujar; si no lo estaba, `Select` solo la abre y el cursor no se mueve.
- La lista se cierra al perder el foco: al dibujar, `open &= trigger.is_focused(window)`. No usar `on_focus_out`: no se dispara en las pruebas.
- La lista va en `deferred`, absoluta bajo el campo, con `occlude`, alto máximo y desplazamiento; al mover el cursor, `ScrollHandle::scroll_to_item`.
- Clic afuera: `on_mouse_down_out` de la lista la cierra, **salvo** que el clic caiga en el campo (comparar con sus `bounds`, leídos de un `ScrollHandle` con `track_scroll`); si no, el clic que debe cerrarla la vuelve a abrir.
- En las pruebas, importar por nombre: `use super::*` junto con `gpui_kit::*` trae la macro `test` y el compilador llega al límite de recursión.

| Transición | Foco | Accesible | Anillo |
|---|---|---|---|
| Llegar con Tab | El campo | `ComboBox` con etiqueta y valor (la opción o el texto de reemplazo) | Borde `WINE` de 2 px, como los demás campos |
| Espacio, Enter, ↓, ↑ o clic, cerrada | No se mueve | `expanded`; cursor en la elegida o en la primera | Igual |
| ↓ y ↑, abierta | No se mueve | Opción activa (`aria_active_descendant`); se detiene en los extremos | Fondo `BLUSH` en la activa |
| Enter, Espacio o clic en una opción | El campo | Valor nuevo, cerrada | Igual |
| Escape | El campo | Cerrada, sin cambiar la elección | Igual |
| Tab o Mayús+Tab, abierta | El control siguiente o anterior | Cerrada, sin cambiar la elección | En el nuevo control |
| Sin opciones | El campo | Se abre vacía; Enter no elige ni entra en pánico | Igual |

Cada opción tiene `Role::ListBoxOption`, su nombre y `aria_selected`. El detalle va debajo, en `MUTED`; en el campo cerrado se ve solo el nombre. El cambio de grosor del anillo no mueve los demás campos.

## Driver

`select <id> "<texto>"`: pulsa el control por id con `press`, dibuja, y busca, entre los elementos con `Role::ListBoxOption` cuyo camino empieza en el del control, el primero con un texto igual a `<texto>`. Lo pulsa. Falla de inmediato si no está el control («el control … no está en la pantalla», como hoy) o la opción («la opción … no está en la lista …»), y deja la lista cerrada con Escape. **Una opción fuera de la zona visible de una lista larga también se debe poder elegir:** se llega con ↓ y se confirma con Enter en lugar de con clic. `press` admite `up` y `down`.

## Lo que no se hace

- No se usa el `Select` de `gpui-component`: no es una dependencia del proyecto.
- No hay búsqueda dentro de la lista, ni selección múltiple, ni registro de pantallas.
- No hay «Agregar cuenta» ni formulario (TASK-003), ni columna «Acciones» (US-004 y US-005).
- No hay desplazamiento vertical de la pantalla (BUG-011).
- Las vistas no deciden textos ni filas.

## Pruebas técnicas

- `rows`: tabla de casos (sin cuentas, varias, opcionales nulos, orden, entidad homónima, cuenta huérfana) y propiedad: cada cuenta de una entidad presente aparece una sola vez, y toda entidad aparece al menos una vez.
- `load`: orden de las consultas, sin entidades no pide cuentas, y cada fallo con su `Source`.
- `Selector`: una prueba por fila de la tabla de transiciones, con teclas reales (`w.press`) y dos selectores en pantalla, y una lista de 30 opciones donde se elige la 27.
- Vista: siete encabezados y los datos de una cuenta a 1280 px.
- Driver: `select` por nombre y por detalle, opción fuera de vista, control y opción ausentes.

## Pruebas existentes que cambian

| Prueba | Qué cambia |
|---|---|
| `cuentas/view.rs`: las que responden un listado **con** entidades (`muestra_entidades`, `open` y las que usan `LISTED` o vuelven a listar) | Se agrega la respuesta `GET accounts` → `[]` y la cuenta de consultas |
| `cuentas/view.rs`: `muestra_nombre_y_remitente_dentro_de_una_ventana_de_360_px` | A 360 px el nombre se ve completo; el remitente se ve al desplazar la tabla; el encabezado de la pantalla no pasa del ancho de la ventana |
| `shell.rs`: las que listan entidades | Igual: respuesta de cuentas y cuenta de consultas |
| `finanzas-ui-driver/src/runner.rs`: `serve_entities` | Agrega `GET /api/accounts` |
| Las que listan `[]` o fallan | **No cambian**: no se piden cuentas |

## Plan de commits

1. `struct(US-003): compartir el envío y el error de la API entre recursos`
2. `feat(US-003): ver las cuentas en Cuentas y entidades` — `load`, `rows`, tabla y pruebas (≈ 170).
3. `feat(US-003): lista para elegir una opción` — `Selector` y pruebas (≈ 100).
4. `feat(US-003): elegir de una lista con el driver` (≈ 30).

`akashic-ui` necesita `gpui-kit = { workspace = true, features = ["test-support"] }` en `[dev-dependencies]`, como `finanzas-ui`: **autorizada**.

## Validación

```
cargo test -p akashic-ui -p finanzas-ui -p finanzas-ui-driver
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@(US-002|ST-001|BUG-005|CH-020)(?![\w-])"
bash ci/validate.sh
```
