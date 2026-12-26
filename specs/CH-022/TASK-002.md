# TASK-002 — Los formularios en el diálogo, con la pregunta antes de descartar

- **Historia:** CH-022
- **Track:** T2
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-001
- **Riesgo:** Medio
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
«Nueva cuenta» y «Nueva entidad» se abren en el diálogo de TASK-001 sobre la tabla, y cerrar con algo escrito pregunta antes de descartar.

## Alcance
`CuentasView`, los dos formularios y sus textos.

## Fuera de alcance
- Cambiar los campos, sus mensajes, el envío o el listado.
- `akashic-ui`: si falta algo ahí, es un BLOCKED.
- Pasos nuevos en el driver, o cambiar cómo busca por id.
- Cambiar la tabla: de `table.rs` solo se toca su prueba.

## Criterios que pone en verde
AC-01 a AC-05 (última tarea: corre el ítem completo).

## Superficie de cambio
`specs/CH-022/TASK-002.scope`.

## Restricciones y permisos
Referencia visual, solo lectura: `/run/media/phaethon/ADATA/Proyectos/Akashic/Akashic_finance/context/akashic-design-system/pantallas/capturas/cuenta-nueva-rosa.png` y `descartar-rosa.png`. Las diferencias acordadas están en las decisiones D-01 a D-08 de la historia.

Sin dependencias nuevas. `finanzas-ui` no escribe medidas en píxeles (`BUG-006.verify`) y todo foco propio es parada de Tab (`BUG-007.verify`).

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `view.rs`: `CuentasView` | existente | Gana `dialog: Dialog`, `discard: FocusHandle` y `asking: Option<Asking>` |
| `view.rs`: `struct Asking { back: Option<FocusHandle> }` | nueva | Estar en la pregunta, y a qué control vuelve el foco |
| `view/discard.rs` | nueva | `impl CuentasView`: `ask_to_close`, `keep_editing`, `discard`, el dibujo de la pregunta y sus pruebas |
| `state.rs`: `untouched_entity(name: &str, senders: &str) -> bool` y `untouched_account(&NewAccount) -> bool` | nuevas, puras | Decir si no hay nada escrito ni elegido |
| `form.rs`: `EntityForm::is_untouched(&App)`; `account_form.rs`: `AccountForm::is_untouched(&App)` | nuevas | Aplicar lo anterior a los datos del formulario |
| `form.rs`: `column` | existente | Pierde el título, que ahora es del diálogo, y el ancho máximo |
| `finanzas-ui-driver/src/runner/controls.rs`: `operate` | existente | Al buscar por texto, operar el control más interno que lo contiene |
| `texts.rs` | existente | `DISCARD_ACCOUNT`, `DISCARD_ENTITY`, `DISCARD_WARNING` («Se pierde lo que escribiste.»), `DISCARD` |

### Cómo funciona
1. **Dibujo.** `render` dibuja **siempre** el listado con sus botones y su aviso y, si hay formulario, le agrega el diálogo como hijo. El contenido del diálogo es el formulario o, si `asking`, la pregunta. El `on_close` del diálogo, «Cancelar», la X y Escape llaman todos a `ask_to_close`.
2. **`ask_to_close`.** En este orden: guardando, nada; en la pregunta, `keep_editing`; formulario intacto, cerrar; con algo escrito, pasar a la pregunta guardando `window.focused(cx)`, `dialog.reset()` y `dialog.focus_close`.
3. **`keep_editing`.** Quita `asking` y devuelve el foco al control que lo tenía (el campo si fue Escape, el botón si fue «Cancelar» o la X). El formulario nunca se destruyó, así que conserva todo, también el mensaje de error. Al recibir el foco, el control se lleva solo a la vista.
4. **`discard`.** Quita `asking`, deja `submission` en `Idle` y cierra. El siguiente formulario es nuevo y está vacío.
5. **Remitentes.** `senders_of` descarta las líneas vacías: un formulario con solo un salto de línea o un espacio en Remitentes parecería intacto. D-09 dice que cuenta cualquier carácter, así que `EntityForm::is_untouched` mira el texto del campo y no la lista ya separada.
6. **Posición de la tabla (D-11).** `show` ya no mueve la pantalla y llama a `dialog.reset()`. `close_form` tampoco la mueve, ni la tabla a lo ancho; `saved` y `saved_account` vuelven al comienzo, porque ahí está el aviso.
7. **Foco al cerrar.** El de hoy en `close_form`: el botón que abrió, o «Reintentar» si el listado falló.
8. **Una consulta que termina con el diálogo abierto** no mueve el foco, como hoy (`view.form.is_some()`), pero ahora el listado se ve actualizado detrás.
9. **La pregunta.** El título es la pregunta; debajo, la línea de aviso, una línea `LINE` como en la captura `descartar-rosa.png`, y «Descartar» (`form::button`, `Emphasis::Primary`, id `descartar-cambios`), que no se estira a todo el ancho.
10. **El driver, por texto.** `operate` toma el primer control enfocable que contiene el texto, y con el diálogo abierto ese es un contenedor (el diálogo tiene foco propio), no el botón. La regla pasa a ser: en orden de dibujo, el primer texto visible igual al pedido que esté dentro de algún control enfocable con id; de esos controles, el de ruta más larga. Así, dos controles separados con el mismo texto se siguen eligiendo en el orden de hoy. La búsqueda por id no cambia.

### Patrón
Ninguno. Un estado explícito en la vista, como `Submission`.

### Qué no se hace
- No se mueve el diálogo al Shell: hay una sola pantalla que lo usa y ya cubre la ventana.
- No se compara con un valor inicial: los dos formularios empiezan vacíos. Lo hará US-004 al editar.
- No se guarda un borrador, ni se limpia el formulario campo por campo.
- No se crea un formulario ni una pregunta genéricos.
- Enter dentro de un campo de una línea sigue sin guardar.

### Comportamiento dinámico
| Transición | Foco | Qué se ve | Anuncio |
|---|---|---|---|
| Pulsar «Agregar…» | Primer campo | Diálogo con el contenido al comienzo; la tabla no se mueve | El nombre del diálogo es el título |
| Cerrar intacto | El botón que lo abrió | La tabla donde estaba | — |
| Cerrar con algo escrito | La X | La pregunta, en la misma caja, más baja | El nombre del diálogo pasa a ser la pregunta |
| X o Escape en la pregunta | El control que lo tenía | El formulario como estaba | — |
| «Descartar» | El botón que abrió | La tabla donde estaba | — |
| Guardando: X, «Cancelar» o Escape | No cambia | «Guardando…» | `cuenta-estado` o `entidad-estado`, como hoy |
| Error al guardar | El campo o «Guardar», como hoy | El mensaje en el diálogo | El `status` de hoy |
| Guardado | El botón que abrió | La tabla al comienzo con el aviso | `entidades-aviso`, como hoy |

El aviso de un registro anterior se quita al abrir un formulario, como hoy.

### Pruebas técnicas
- `untouched_*`: `proptest` sobre los textos de cada campo; intacto si y solo si todos están vacíos. Casos fijos: un espacio en cada campo por separado, un salto de línea en Remitentes, una sola lista elegida.
- Secuencias (`proptest`): órdenes abrir, escribir, borrar, pedir cerrar, descartar y volver, contra un modelo de tres estados (cerrado, formulario, pregunta) con «hay texto». Tras cada orden coinciden el estado, lo escrito y si hay foco dentro del diálogo.
- Las tres formas de cerrar, en los dos formularios, intactos y con datos.
- Remitentes en dos líneas: vuelven de la pregunta con sus saltos de línea y se guardan las dos.
- «Descartar» devuelve el foco al botón que abrió (D-14).
- Volver de la pregunta conserva los seis datos de la cuenta, el mensaje de error y el foco, y después se guarda con un solo `POST`.
- Mientras guarda, ninguna de las tres cierra ni pregunta; hay un solo envío.
- Tras descartar un formulario que tenía un error, el siguiente se abre vacío y sin mensaje.
- Con la pantalla desplazada, abrir y cancelar no la mueven; guardar la lleva al comienzo.
- Una consulta que termina con el diálogo abierto actualiza la tabla y no quita el foco.
- De las pasadas adversariales (`plan.md`):
  - **C-11, C-23** Guardado retenido: Escape tres veces, la X, «Cancelar» y un clic fuera no hacen nada; si después falla, se ve el formulario con el mensaje, sin pregunta ni cierre aplazados.
  - **C-24** Fallo, segundo guardado retenido con intentos de cerrar, y éxito: una sola cuenta y el diálogo cerrado.
  - **C-20, C-30** Ventana baja: con el foco en la X, Av Pág mueve el contenido; pulsarla de más en los extremos no mueve lo de atrás.
  - **C-21** Escape cinco veces seguidas alterna pregunta y formulario, y nunca cierra.
  - **C-06, C-27, C-28** Escribir y borrar todo vuelve a estar intacto; borrar el texto con una opción elegida, no.

### Pruebas que la tarea obliga a cambiar
| Prueba | Por qué | En la superficie |
|---|---|---|
| `view/entity.rs`: `abrir_o_cerrar_un_formulario_vuelve_al_comienzo` | D-11: ahora solo al guardar | sí |
| `view/entity.rs`: `recorre_con_tab_los_campos_y_los_botones`; `view/account.rs`: `registra_una_cuenta_solo_con_teclado` | Mayús+Tab desde el primer campo va a la X y no al menú | sí |
| `table.rs`: `la_tabla_vuelve_a_la_primera_columna_al_cerrar_un_formulario` | D-11: al cancelar, la tabla queda como estaba. Tomar la posición antes de abrir, afirmar que es la misma al cancelar, y renombrarla | sí |
| `runner/tests/controls.rs` | Se agrega un caso: un botón dentro de un contenedor con foco propio se pulsa por su texto; dos controles separados con el mismo texto, el primero | sí |
| Las que cancelan con datos escritos en `view/entity.rs` y `view/account.rs` | Ahora aparece la pregunta | sí |
| `shell.rs`: `en_una_ventana_baja_el_foco_del_formulario_queda_a_la_vista` y `la_barra_sigue_al_alto_del_contenido` | Se desplaza `dialogo`, no `contenido`; un formulario ya no alarga la pantalla | sí |
| Las que montan `CuentasView` sin `Root` y dependen de Tab | El foco capturado lo aplica `Root` | sí |
| `finanzas-ui-driver/src/runner/tests/accounts.rs` | Solo si una aserción depende de que el formulario reemplace la tabla | sí |

Ninguna aserción sobre lo que se envía, los mensajes o el foco tras un error cambia.

## Plan de commits
0. `fix(CH-022): press the innermost control that shows a text` — driver y su prueba. Puede ir después del commit 1, que ya está hecho.
1. `feat(CH-022): open the account and entity forms in a dialog` — dibujo, `column`, posición de la tabla y sus pruebas. Cancelar cierra, como hoy.
2. `feat(CH-022): ask before discarding what was written` — la pregunta, `untouched_*`, textos y sus pruebas.

## Validación
```
cargo test -p finanzas-ui -p finanzas-ui-driver
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash specs/ST-001/BUG-006.verify && bash specs/ST-001/BUG-007.verify
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@CH-022(?![\w-])"
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@(US-002|US-003|ST-001|CH-020|BUG-011)(?![\w-])"
```

## Presupuesto
- **Producción:** 160 líneas (driver 10, dibujo y estado en `view.rs` 45, `view/discard.rs` 65, formularios y textos 40)
- **Pruebas:** 330 líneas
