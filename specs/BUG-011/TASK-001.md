# TASK-001 — El contenido se desplaza a lo alto y el foco queda a la vista

- **Defecto:** BUG-011
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
Lo que no cabe a lo alto en Inicio y en Cuentas se alcanza con la rueda, la barra, las teclas de página y Tab. El menú no se mueve.

## Alcance
Un contenedor con desplazamiento en `akashic-ui`, usado una vez por el Shell; las teclas de página; llevar a la vista el control que recibe el foco; las teclas nuevas del driver.

## Fuera de alcance
- El desplazamiento a lo ancho de la tabla (TASK-002): `cuentas/table.rs` no se toca.
- Animar el desplazamiento, recordar la posición por pantalla, fijar encabezados.
- La lista abierta de un `Selector`: conserva su propio desplazamiento y no se le agrega barra.
- Cambiar textos, medidas u orden de los controles.

## Criterios que pone en verde
AC-01 y AC-02 (`TASK-001.criteria`).

## Superficie de cambio
`specs/BUG-011/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas. `gpui_kit::base` ya trae `Scrollbar`, `ScrollbarMode` y `ElementExt::on_prepaint`; `finanzas-ui` no escribe medidas en píxeles (`BUG-006.verify`).

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `akashic-ui/src/scroll.rs`: `scroll_area(id, &ScrollHandle, content) -> Div` | nueva | Dibujar el contenido desplazable a lo alto con su barra encima |
| `scroll.rs`: `reveal_offset(viewport, target, offset) -> Point<Pixels>` | nueva, pura | Calcular el desplazamiento mínimo que deja un rectángulo a la vista |
| `scroll.rs`: `reveal_on_focus(control, id, &FocusHandle)` | nueva | Pedir que un control que acaba de recibir el foco quede a la vista |
| `scroll.rs`: `page_key(&Keystroke) -> Option<PageMove>` y `PageMove::apply(&ScrollHandle)` | nueva | Traducir una tecla de página a un movimiento, y aplicarlo |
| `metrics.rs`: `SCROLLBAR_WIDTH` (6) | existente | Medida de la barra. El largo mínimo es `CONTROL_HEIGHT` |
| `Shell` | existente | Tener el `ScrollHandle`, montar el contenedor en el área de contenido y atender las teclas de página |
| `CuentasView::new` | existente | Recibir un clon del `ScrollHandle` y volver al comienzo al abrir o cerrar un formulario |
| `cuentas/view/page.rs`, `inicio/view.rs` | existentes | Crecer con su contenido: alto mínimo el del área, no alto fijo |
| `form::button`, los dos «Reintentar» y el campo de `Selector` | existentes | Usar `reveal_on_focus` |
| `finanzas-ui-driver/src/runner.rs` | existente | Aceptar `pageup`, `pagedown`, `home`, `end`, `left` y `right` en `press` |

### Cómo funciona
1. **Contenedor.** Un `div` relativo que ocupa el área; dentro, el que se desplaza (`id`, `track_scroll`, `overflow_y_scroll`, con `test_support()`) y, encima, `Scrollbar::vertical(&handle)` en una capa absoluta del mismo tamaño. `ScrollbarMode::Always`, que solo dibuja si no cabe (comprobalo con una prueba); riel sin color; pulgar `Tea::MUTED`. Los estilos de la barra van en una función privada, porque TASK-002 los reutiliza. El modelo a seguir es `gpui-component/src/scroll/scrollable.rs`, sin usar ese crate.
2. **Foco a la vista.** GPUI trae `Window::request_autoscroll(bounds)` y `take_autoscroll()`, que valen solo en *prepaint*. Los campos de texto de la biblioteca ya lo piden cuando reciben el foco o se mueve el cursor. `reveal_on_focus` hace lo mismo para nuestros controles, con `on_prepaint`. El contenedor lo atiende en `on_children_prepainted`: toma la petición, calcula `reveal_offset`, cambia el `ScrollHandle` si hace falta y pide otro cuadro para que se vea (`cx.notify()` se pierde durante el dibujo: ver el comentario de `on_prepaint`).
3. **Solo al recibir el foco.** `reveal_on_focus` recuerda si el control ya estaba enfocado en el cuadro anterior (`window.use_keyed_state`), y pide solo en el cambio. Si pidiera siempre, nadie podría alejarse con la rueda del control enfocado.
4. **No se mueve bajo el puntero.** Un clic enfoca al bajar el botón. Si el contenido se moviera ahí, al soltarlo el puntero estaría sobre otra cosa y el clic se perdería. Por eso no se pide si la última entrada no fue del teclado (`window.last_input_was_keyboard()`) y el puntero está sobre el control (`window.mouse_position()`).
5. **`reveal_offset`.** Si el rectángulo cabe y ya está entero a la vista, no cambia nada. Si queda por debajo o por encima, se mueve lo justo. Si es más alto que el área, se alinea su comienzo. Solo cambia `y`.
6. **Teclas.** `on_key_down` en el `div` raíz del Shell, sin acciones ni `KeyBinding`: dentro de un campo, la biblioteca ya consume esas teclas y no llegan. Sin nada enfocado, GPUI despacha por encima del Shell; ese caso se cubre con `cx.observe_keystrokes`, igual que hace `gpui-base/src/root.rs` con Tab (mismas tres condiciones: ninguna acción la tomó, es esta ventana, nada enfocado). Los dos caminos usan `page_key`. Con Ctrl, Alt o Mayús no se hace nada.
7. **Movimientos.** Av Pág y Re Pág mueven el alto del área menos un `CONTROL_HEIGHT`, para no perder la línea que se leía. Inicio y Fin van a los extremos. `apply` acota entre 0 y `max_offset`.
8. **Volver al comienzo (D-06).** `Shell::go` al cambiar de pantalla, y `CuentasView::show` y `close_form`. Un listado que se recarga no mueve nada.

### Patrón
Ninguno. Funciones sobre `ScrollHandle`, que ya es un tipo compartido de la biblioteca.

### Qué no se hace
- No se crea una entidad ni un trait para el contenedor: hay un solo desplazamiento vertical y su estado es el `ScrollHandle`.
- No se activa `gpui-component` ni su `Scrollable`: la barra de `gpui-base` alcanza.
- No se cambia el tema global de barras: los estilos van en la barra.
- No se guarda qué control está enfocado en el Shell ni en el contenedor.
- El driver no gana un paso `scroll`: la rueda se prueba con `TestWindowExt::scroll`.

### Comportamiento dinámico
| Transición | Foco | Contenido | Anillo |
|---|---|---|---|
| Tab o Mayús+Tab a un control fuera de la vista | Ese control | Se mueve lo mínimo hasta mostrarlo entero | El de hoy, sin recortar |
| Tab al menú | El menú | No se mueve | El de hoy |
| Guardar con error | El campo por corregir, como hoy | Lo mínimo para verlo; el mensaje también se ve si caben los dos (D-07) | El de hoy |
| Abrir o cerrar un formulario; cambiar de pantalla | Como hoy | Al comienzo | El de hoy |
| Rueda, arrastrar la barra o tecla de página | No cambia | Se mueve; el control enfocado puede salir de la vista | — |
| La ventana crece y todo cabe | No cambia | Vuelve a 0 y la barra desaparece | — |

La barra no recibe foco ni se anuncia. Las regiones `status` no cambian.

### Pruebas técnicas
- `reveal_offset`: sobre una cuadrícula de posiciones y tamaños, el resultado deja el rectángulo a la vista si cabe, y no cambia nada si ya estaba. Más un caso por fila: por encima, por debajo, más alto que el área.
- `page_key`: las cuatro teclas; con un modificador, `None`; otra tecla, `None`.
- Contenedor: la barra aparece si no cabe y no está si cabe; la rueda desplaza y no pasa de los extremos.
- Shell, a 1280 × 800 y con más entidades de las que caben: Fin muestra la última y el menú conserva su posición; Inicio vuelve. Repetir una con `window.blur` (nada enfocado).
- Shell, Inicio en una ventana de 200 px de alto con el servicio caído: «Reintentar» se alcanza.
- Formulario de cuenta en una ventana baja: Tab hasta «Cancelar» y vuelta con Mayús+Tab, cada control entero dentro del área; Fin dentro de un campo de texto mueve el cursor y no la pantalla.
- Un clic en un botón a medio ver lo activa.
- Con el foco en un control, la rueda se aleja de él y no vuelve sola.
- Abrir un formulario con la lista desplazada la deja al comienzo.

De las pasadas adversariales (`plan.md`, C-01 a C-07):
- **C-01** Desde la mitad del contenido, Re Pág, Av Pág, Inicio y Fin con Ctrl, Alt o Mayús no mueven nada.
- **C-02** Dentro de un campo de texto, con el contenido a medio desplazar: Fin, Inicio y Av Pág no lo mueven, y un carácter escrito después cae donde quedó el cursor.
- **C-03** Tras alejarse con la rueda y redibujar, nada salta; el siguiente Tab, y también Mayús+Tab, sí lleva a la vista el control que recibe el foco.
- **C-04** Guardar con error, alejarse con la rueda y pulsar «Guardar» otra vez sin corregir: el campo vuelve a verse.
- **C-05** La barra sigue al alto del contenido sin cambiar la ventana: no está en un listado que cabe, aparece con un formulario que no cabe y desaparece al cancelar.
- **C-06** Al agrandar la ventana hasta que todo cabe, el contenido vuelve al comienzo y no hay barra; al achicarla vuelve la barra. Con pocos píxeles fuera también hay barra, y Fin los muestra.
- **C-07** Con el foco en un botón, las teclas de página mueven el contenido.

### Pruebas que la tarea obliga a cambiar
| Prueba | Por qué | En la superficie |
|---|---|---|
| Las cuatro llamadas a `CuentasView::new` en `cuentas/view.rs` | Un parámetro más | sí |
| `shell.rs`, `inicio/view.rs`, `cuentas/view/{account,entity}.rs` | Solo se agregan casos; ninguna aserción de hoy cambia | sí |
| `runner/tests/controls.rs` del driver | Se agrega un caso de las teclas nuevas | sí |

Si una aserción de posición de hoy se pone roja, el contenedor cambió el diseño: se corrige el contenedor, no la prueba.

## Plan de commits
1. `feat(BUG-011): add a vertical scroll area that reveals the focused control` — `scroll.rs`, `metrics.rs`, `Selector` y sus pruebas.
2. `fix(BUG-011): scroll the screens of the desktop client` — Shell, páginas, `CuentasView`, botones y sus pruebas.
3. `feat(BUG-011): accept the page and side keys in the driver` — driver y su prueba.

## Validación
```
cargo test -p akashic-ui -p finanzas-ui -p finanzas-ui-driver
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash specs/ST-001/BUG-006.verify && bash specs/ST-001/BUG-007.verify
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@BUG-011-AC-0[12](?![\w-])"
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@(US-002|US-003|ST-001|CH-020)(?![\w-])"
```

## Presupuesto
- **Producción:** 230 líneas (scroll.rs 140, Shell 40, vistas y botones 45, driver y medidas 5)
- **Pruebas:** 330 líneas
