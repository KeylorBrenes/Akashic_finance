# TASK-002 — La tabla de cuentas se desplaza a lo ancho con barra y teclado

- **Defecto:** BUG-011
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-001
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
En una ventana angosta, la tabla de cuentas muestra una barra horizontal, recibe Tab y se mueve con las flechas. Si cabe, nada de eso aparece.

## Alcance
`cuentas::table` y el estado que necesita en `CuentasView`; una función de la barra horizontal en `akashic-ui/src/scroll.rs`.

## Fuera de alcance
- Las columnas, sus anchos y el corte de los textos.
- Las flechas arriba y abajo, y elegir filas o celdas con el teclado.
- El Shell y el desplazamiento vertical de TASK-001.

## Criterios que pone en verde
AC-03 (última tarea: sin `.criteria`, corre todo el ítem).

## Superficie de cambio
`specs/BUG-011/TASK-002.scope`.

## Restricciones y permisos
Sin dependencias nuevas.

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `scroll.rs`: `side_bar(id, &ScrollHandle, within: &ScrollHandle)` | nueva | Dibujar la barra horizontal al pie de la parte visible |
| `cuentas/table.rs`: `table(rows, scroll, page, focus)` | existente | Dibujar la tabla y atender sus flechas |
| `CuentasView` | existente | Conservar el `ScrollHandle` y el `FocusHandle` de la tabla |

### Cómo funciona
1. **Cabe o no cabe:** `scroll.max_offset().x > 0`, del cuadro anterior. Cuando cambia (primera carga, otro ancho), hace falta otro cuadro: que la pantalla quede bien sin que el dueño toque nada se comprueba con una prueba.
2. **Foco:** `cx.focus_handle().tab_stop(true)` en la vista (`BUG-007.verify`), y `track_focus` en la tabla solo si no cabe. Orden de Tab: después de «Agregar entidad» y antes de `nav-inicio`. Anillo: borde `Tea::WINE` como los botones, con el borde siempre presente para que nada se mueva al enfocar.
3. **Flechas:** `on_key_down` en la tabla. Cada pulsación mueve un cuarto del ancho visible, acotado a los extremos; con modificador, nada. Detiene la propagación solo de las dos flechas: las teclas de página siguen hasta el Shell.
4. **Rueda:** `restrict_scroll_to_axis()` en la tabla. Sin eso, GPUI convierte la rueda vertical en movimiento a lo ancho y la pantalla no baja mientras el puntero está sobre la tabla.
5. **Barra al pie de lo visible (D-08):** `Scrollbar::horizontal(scroll)` con los estilos de TASK-001 y `viewport_bounds` igual a la intersección de los límites de la tabla y los del contenedor vertical.
6. **Traer la tabla a la vista:** `reveal_on_focus`, como los demás controles. Más alta que el área, se alinea su comienzo.
7. **Accesibilidad:** `Role::Group` con nombre «Cuentas» (texto nuevo en `cuentas/texts.rs`), solo como parada de Tab; no es un control nuevo para el dueño.
8. Si la tabla estaba enfocada y la ventana crece hasta que cabe, el foco va a «Agregar entidad», para que no quede en un elemento que ya no lo recibe.

### Patrón
Ninguno.

### Qué no se hace
- No se generaliza una tabla: hay una sola.
- No se agrega un segundo contenedor con entidad propia.
- No se cambia `ACCOUNTS_TABLE_WIDTH`.

### Pruebas técnicas
- A 360 px: Tab llega a `cuentas-tabla`; flecha derecha hasta el final muestra «Remitentes»; izquierda vuelve; más pulsaciones no pasan de los extremos.
- A 1280 px: Tab va de `agregar-entidad` a `nav-inicio` y no hay barra.
- Rueda vertical sobre la tabla angosta y larga: baja la pantalla y no cambia el desplazamiento a lo ancho. Rueda horizontal: como hoy.
- La barra queda dentro del área visible con una tabla más larga que la ventana, antes y después de bajar.
- Con la tabla enfocada, las cuatro teclas de página mueven la pantalla y no el desplazamiento a lo ancho; las flechas no mueven la pantalla (C-08).
- Al pasar de 360 a 1280 px con la tabla enfocada, el foco queda en `agregar-entidad`. Si el foco estaba en otro control, se queda ahí; si solo crece el alto, la tabla conserva el foco y la barra (C-09).

### Pruebas que la tarea obliga a cambiar
| Prueba | Por qué | En la superficie |
|---|---|---|
| Las de `cuentas/view.rs` que recorren Tab a menos de 900 px con entidades, si las hay | Una parada más | sí |
| `adapta_la_navegacion_a_760_px…` (`shell.rs`) | No cambia: no tiene entidades, así que no hay tabla | no |

## Plan de commits
1. `fix(BUG-011): scroll the accounts table with a visible bar and the keyboard` — todo con sus pruebas.

## Validación
```
cargo test -p akashic-ui -p finanzas-ui
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash specs/ST-001/BUG-006.verify && bash specs/ST-001/BUG-007.verify
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@(BUG-011|US-003|ST-001)(?![\w-])"
```

## Presupuesto
- **Producción:** 90 líneas
- **Pruebas:** 130 líneas
