# TASK-001 — El componente de diálogo

- **Historia:** CH-022
- **Track:** T2
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Medio
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
`akashic-ui` ofrece un diálogo modal con título, X, contenido que se desplaza si no cabe, foco capturado y Escape. Todavía ninguna pantalla lo usa.

## Alcance
El componente y sus medidas, el icono de la X, una variante del contenedor con desplazamiento, y la prioridad de dibujo de la lista de `Selector`.

## Fuera de alcance
- `finanzas-ui` (TASK-002). La pregunta antes de descartar es de la pantalla, no del diálogo.
- Un diálogo encima de otro, animaciones, tema Velada, un sistema general de iconos.

## Criterios que pone en verde
Ninguno (`none`): pone en verde las pruebas técnicas de esta nota.

## Superficie de cambio
`specs/CH-022/TASK-001.scope`.

## Restricciones y permisos
Referencia visual, solo lectura: `/run/media/phaethon/ADATA/Proyectos/Akashic/Akashic_finance/context/akashic-design-system/pantallas/capturas/cuenta-nueva-rosa.png` y `descartar-rosa.png`. Las diferencias acordadas están en las decisiones D-01 a D-08 de la historia.

Sin dependencias nuevas: `gpui_kit::base` ya trae `Dialog` y `DialogPopup`, y `gpui_kit::svg()` tiene `data(&[u8])`.

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `akashic-ui/src/dialog.rs`: `struct Dialog { focus, close, scroll }` | nueva | Guardar entre dibujos el foco del diálogo, el de la X y la posición del contenido |
| `Dialog::new(cx: &mut App) -> Self` | nueva | Crear esos tres |
| `Dialog::reset(&self)` | nueva | Dejar el contenido al comienzo; lo llama la pantalla cuando cambia lo que muestra |
| `Dialog::focus_close(&self, &mut Window, &mut App)` | nueva | Enfocar la X |
| `Dialog::render(&self, title: &'static str, content: impl IntoElement, on_close: impl Fn(&mut Window, &mut App) + Clone + 'static, &Window, &mut App) -> impl IntoElement` | nueva | Dibujar el diálogo sobre la ventana |
| `scroll.rs`: `fitted_scroll_area(id, &ScrollHandle, content) -> Div` | nueva | Como `scroll_area`, pero mide lo que su contenido hasta el alto que le dejen |
| `selector.rs`: `list` | existente | Dibujar la lista por encima de un diálogo |
| `metrics.rs` | existente | `DIALOG_WIDTH` 490, `DIALOG_RADIUS` 13, `DIALOG_PADDING` 26, `DIALOG_MARGIN` 16, `ICON_SIZE` 18 |
| `theme.rs`: `RosaDeTe::SHADE` | existente | `#2a142563`, el fondo oscurecido (con alfa; no está en el JSON de tokens, viene de `web/bundle.css`) |
| `assets/x.svg` y `assets/Licencias.txt` | nuevos | El icono aprobado y su licencia: copiarlos tal cual de `specs/CH-022/` |

### Cómo funciona
1. **Base.** `gpui_kit::base::Dialog` con `focus_handle(self.focus)`, `accessibility_label(title)`, `close_on_backdrop_press(false)`, `backdrop(...)` y `popup(...)`. Ya se dibuja por encima de toda la ventana aunque se monte dentro de una zona que se desplaza, y con `gpui_kit::base::Root` ya hace dar la vuelta a Tab.
2. **Enter.** Esa base asocia Enter a su propia acción y se la queda: un botón de adentro no respondería. `on_ok(|_, _, cx| { cx.propagate(); false })` la deja pasar. Comprobado en un prototipo: sin eso «Guardar» con teclado no hace nada.
3. **Escape.** `on_cancel` llama a `on_close` y devuelve `false`: el diálogo nunca se cierra solo, lo decide la pantalla. Con una lista de `Selector` desplegada, la lista se queda con Escape; no hay que hacer nada.
4. **El fondo.** `div` absoluto, `inset_0`, color `SHADE`, con `occlude()`: así ni el clic ni la rueda llegan a lo de atrás.
5. **La caja.** `DialogPopup`, en columna: encabezado fijo y contenido. Ancho `DIALOG_WIDTH` o el de la ventana menos dos `DIALOG_MARGIN`, el menor; alto máximo, el de la ventana menos dos `DIALOG_MARGIN`. Fondo `CARD`, texto `INK` de `BODY_SIZE`, borde `GOLD` de 1 px.
6. **Encabezado.** Título (`SECTION_SIZE`, `SEMIBOLD`) y la X a la derecha, con una línea `LINE` debajo. La X: id `cerrar-dialogo`, `Role::Button`, nombre «Cerrar», `CONTROL_HEIGHT` de lado, borde de `FOCUS_RING` que en reposo es del color `CARD` y con foco `WINE`; `hover` `SOFT`. El icono, `svg().data(include_bytes!(...))`, color `INK`.
7. **Contenido.** `fitted_scroll_area("dialogo", ...)`. Comparte con `scroll_area` la función `reveal`, el eje restringido y la barra: extraé lo común, no lo copiés. La barra **no puede tapar los campos**: la zona se extiende sobre los márgenes laterales de la caja (margen negativo y relleno del mismo ancho, comprobado en el prototipo con 20 px) y la barra cae ahí. El relleno también deja sitio al anillo de foco en los cuatro lados.
8. **Teclas de página.** El diálogo las atiende con `page_key` y detiene la propagación. Si no, llegan al Shell y mueven la pantalla de atrás. Un campo de texto ya se las queda antes. También las detiene cuando el contenido cabe.
9. **La lista de `Selector`.** Hoy es `deferred(...)` con prioridad 0 y el diálogo usa 10: quedaría dibujada debajo. Lleva una prioridad mayor (20), en una constante con el motivo.

### Patrón
Ninguno. Una estructura con tres manejadores que dibuja, como `Selector` pero sin entidad propia: no tiene estado que notificar.

### Qué no se hace
- No se usa `DialogHandle` ni `DialogTrigger`: la pantalla ya sabe si está abierto.
- No se usa `AlertDialog` para la pregunta: es el mismo diálogo con otro contenido (TASK-002).
- No se activa `gpui-component`.
- No se crea un módulo de iconos ni un `AssetSource`: hay un solo icono y se incrusta.
- El diálogo no sabe de formularios, de «descartar» ni de textos de una pantalla. «Cerrar» es suyo.

### Comportamiento dinámico
| Transición | Foco | Contenido | Anillo |
|---|---|---|---|
| Tab en el último control, Mayús+Tab en el primero | Da la vuelta dentro | Se mueve lo mínimo para mostrarlo | El de cada control |
| Tab a la X | La X | No se mueve | `WINE` |
| Escape, o clic, Enter o Espacio en la X | Lo decide la pantalla en `on_close`, llamado una sola vez | — | — |
| Clic en el fondo | No cambia | No cambia | — |
| Tecla de página fuera de un campo | No cambia | Se mueve; lo de atrás no | — |
| La ventana crece y todo cabe | No cambia | Vuelve a 0 y la barra desaparece | — |

### Pruebas técnicas
Con una vista de prueba que tenga botones detrás y, dentro del diálogo, un campo, un `Selector` y dos botones, montada en `Root`:
- Tab y Mayús+Tab dan la vuelta sin pasar por los botones de atrás.
- Enter y Espacio activan un botón de adentro **una** vez; en la X llaman a `on_close` una vez.
- Escape llama a `on_close` una vez; con la lista desplegada, la cierra y no llama a `on_close`; el siguiente sí.
- Clic en el fondo y sobre un botón de atrás: ni `on_close`, ni el botón, ni cambia el foco. La rueda sobre el fondo no mueve una zona de atrás.
- La lista desplegada se elige con un clic dentro del diálogo.
- Ventana de 300 px de alto: Av Pág y Fin mueven el contenido, la X no se mueve, la zona de atrás no se mueve, y cada control enfocado con Tab queda entero a la vista. `reset` vuelve al comienzo.
- Si cabe, no hay barra y la caja mide lo que su contenido. Si no cabe, la barra no se cruza con ningún campo.
- Anchos de 360 y 1280 px: la caja queda dentro de la ventana, centrada, y mide lo pedido.
- El diálogo tiene `Role::Dialog` y su nombre es el título.

### Pruebas que la tarea obliga a cambiar
Ninguna: `scroll_area` y `Selector` conservan su comportamiento. Si una prueba de hoy se pone roja, se corrige el código.

## Plan de commits
1. `struct(CH-022): share the scrolling parts between scroll areas`, si hace falta extraer lo común.
2. `feat(CH-022): add a scroll area as tall as its content`
3. `feat(CH-022): add a modal dialog that keeps the focus` — `dialog.rs`, medidas, color, lista de `Selector` y sus pruebas.

## Validación
```
cargo test -p akashic-ui
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

## Presupuesto
- **Producción:** 170 líneas (dialog.rs 115, scroll.rs 35, medidas, color y selector 20)
- **Pruebas:** 280 líneas
