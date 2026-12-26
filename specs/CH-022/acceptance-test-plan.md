# Plan de pruebas de aceptación — CH-022

Pruebas en `tests/acceptance/CH-022.spec.ts` (18). Solo interfaz, por el driver. No hay comandos de verificación ni pruebas de caracterización: las 18 fallan hoy.

## Cómo se observa
- El foco se comprueba por lo que hace Enter: despliega la lista con el foco (y se ve cuál es por sus opciones), pulsa «Guardar» (sale el aviso) o la X.
- Lo elegido en una lista se lee en el volcado de textos; lo escrito, guardando y leyendo la API.
- El oscurecimiento se mide en la captura, en (2, 797) y (1277, 797), contra `#2a142563` mezclado con `side` y `paper` (se salta en Windows).
- AC-05 usa el formulario de BUG-011 a 360 px, con un aviso de error largo. «La pantalla de atrás no se mueve»: una entidad sigue a la vista y otra sigue fuera.

## Negativos y límites
- Un solo espacio, un solo salto de línea, cada campo por sí solo y una sola opción elegida: preguntan.
- Escribir y borrar todo, también después de haber visto la pregunta: no pregunta.
- Vaciar un campo con otra opción elegida: pregunta.
- Enter nada más aparecer la pregunta no descarta.
- Error al guardar: sigue preguntando y se puede reintentar.
- Teclas de página más allá de cada extremo, dos vueltas.

## Casos adversariales
| Caso | Dónde quedó |
|---|---|
| C-01 | AC-01: diálogo sobre la tabla y primer campo; AC-01: oscurecido |
| C-02 | AC-02 «Nueva cuenta», con el orden real (Entidad, Alias, Tipo, Moneda, Últimos 4, Buzón) |
| C-03, C-15 | AC-02: clic en el menú o en la tabla (ver supuesto S-01 sobre la zona oscurecida) |
| C-04 | AC-03: sin tocar, una prueba por formulario |
| C-05, C-16, C-29 | AC-03: lista desplegada |
| C-06, C-28 | AC-03: borrar todo |
| C-07, C-22 | AC-04: un solo espacio |
| C-08 | AC-04: volver con todo y guardar |
| C-09 | AC-04: cada campo por sí solo (Tipo, con «Descartar»); AC-04: «Nueva cuenta» abre vacío |
| C-10 | AC-04: salto de línea |
| C-11, C-20, C-21, C-23, C-24, C-30 | Pruebas técnicas de TASK-002. La de AC-05 pasa además por los extremos (C-20) |
| C-12 | AC-05 |
| C-13 | AC-02 «Nueva entidad» |
| C-14 | AC-02: en la pregunta |
| C-17, C-27 | AC-04: cada campo por sí solo |
| C-18 | En parte, en AC-02 (pregunta) y AC-04 (error al guardar), con un solo remitente. Varias líneas: prueba técnica (S-02) |
| C-19 | AC-04: después de un error al guardar |
| C-25, C-26 | AC-03: después de guardar o de descartar |

## Pruebas de otros ítems (revisar línea por línea)
Cambios neutrales, verdes hoy:
- `US-003.spec.ts`, «AC-01 "Agregar cuenta" aparece…»: tras «Cancelar», `descartarSiPregunta`.
- `BUG-011.spec.ts`, «AC-02 Con Tab llego a "Cancelar"…»: tras Enter en «Cancelar», `descartarSiPregunta`; el comentario ya no cita D-06 (lo reemplaza en parte D-11). Las aserciones no cambian.

Movimientos sin cambio de comportamiento, para un commit `struct:`:
- `textos` de US-003 a `support/pantalla.ts`.
- `entidades` de US-003 a `support/entidades.ts`.
- `esperarColor` de CH-020 a `support/captura.ts`.
- `abrir`, `registrarVarias` y `formularioQueNoCabe` de BUG-011 a `support/formulario-largo.ts`.

Regresión (`@(US-002|US-003|BUG-011|CH-020|ST-001)`): 75 de 75 verdes. En una corrida anterior, en paralelo con el RED, falló una de BUG-011 AC-02 porque el servidor no respondió en 12 s; sola, pasó. Que sigan verdes después del cambio solo se puede comprobar con la implementación.

## RED confirmado
Con `finanzas-server` y `finanzas-ui-driver` compilados en el worktree. `node ci/red-check.mjs <red.json> CH-022 0 specs/CH-022/CH-022.md`:

```text
Item: @CH-022 | tests found: 18 | run: 18
  - [failed] AC-01 «Agregar cuenta» y «Agregar entidad» abren su formulario en un diálogo sobre la tabla, con el cursor en el primer campo  →  Error: expect "avisos-iaibmidodd@banco.example"
  - [failed] AC-01 Con el diálogo abierto, el menú y el fondo se ven oscurecidos  →  Error: píxel (2, 797) = 247,223,228; se esperaba #a7909a
  - [failed] AC-02 En «Nueva cuenta», Tab y Mayús+Tab dan la vuelta por la X, los seis campos, Guardar y Cancelar  →  Error: la lista con el foco
  - [failed] AC-02 En «Nueva entidad», Tab y Mayús+Tab dan la vuelta sin salir del diálogo, también por «Remitentes»  →  Error: expect "vuelta-imbkjgpjbh@banco.example"
  - [failed] AC-02 Un clic en el menú o en la tabla no cierra el diálogo ni hace nada de lo que hay detrás  →  Error: expect "Nueva cuenta"
  - [failed] AC-02 En la pregunta, el foco da la vuelta entre la X y «Descartar» y un clic detrás no hace nada  →  Error: expect "¿Descartar esta entidad?"
  - [failed] AC-03 «Nueva cuenta» sin tocar se cierra sin preguntar con Escape, la X o «Cancelar», y el foco vuelve a su botón  →  Error: expect "Agregar entidad"
  - [failed] AC-03 «Nueva entidad» sin tocar se cierra sin preguntar con Escape, la X o «Cancelar», y el foco vuelve a su botón  →  Error: expect "Agregar entidad"
  - [failed] AC-03 Con una lista desplegada, el primer Escape cierra solo la lista, haya o no algo escrito  →  Error: expect "Agregar entidad"
  - [failed] AC-03 Si borro todo lo escrito, el formulario vuelve a estar intacto y se cierra sin preguntar  →  Error: click cerrar-dialogo
  - [failed] AC-03 Después de guardar o de descartar, el siguiente formulario abre intacto y se cierra sin preguntar  →  Error: expect "Agregar entidad"
  - [failed] AC-04 Un solo espacio ya cuenta: se me pregunta, con el foco en la X, y «Descartar» no guarda nada  →  Error: expect "¿Descartar esta cuenta?"
  - [failed] AC-04 Con la X o Escape vuelvo de la pregunta con todo lo escrito y elegido, y puedo guardarlo  →  Error: expect "¿Descartar esta cuenta?"
  - [failed] AC-04 Cualquier campo por sí solo basta para que se me pregunte, y sigue ahí al volver  →  Error: expect "¿Descartar esta cuenta?"
  - [failed] AC-04 Con «Descartar» se cierra, no se guarda nada y «Nueva cuenta» abre vacío  →  Error: click cerrar-dialogo
  - [failed] AC-04 Un salto de línea en «Remitentes» cuenta como escrito y «Descartar» lo elimina  →  Error: expect "¿Descartar esta entidad?"
  - [failed] AC-04 Después de un error al guardar se me sigue preguntando, y vuelvo con lo escrito para reintentar  →  Error: expect "¿Descartar esta entidad?"
  - [failed] AC-05 Si el diálogo no cabe, las teclas de página y Tab mueven su contenido, el título y la X siguen a la vista y la pantalla de atrás no se mueve  →  Error: expect "Banco 0 kgpjeiloml"

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 «Agregar cuenta» y «Agregar entidad» abren su formulario en un diálogo sobre la tabla, con el cursor en el primer campo | failed | Error: expect "avisos-iaibmidodd@banco.example" |
| AC-01 | AC-01 Con el diálogo abierto, el menú y el fondo se ven oscurecidos | failed | Error: píxel (2, 797) = 247,223,228; se esperaba #a7909a |
| AC-02 | AC-02 En «Nueva cuenta», Tab y Mayús+Tab dan la vuelta por la X, los seis campos, Guardar y Cancelar | failed | Error: la lista con el foco |
| AC-02 | AC-02 En «Nueva entidad», Tab y Mayús+Tab dan la vuelta sin salir del diálogo, también por «Remitentes» | failed | Error: expect "vuelta-imbkjgpjbh@banco.example" |
| AC-02 | AC-02 Un clic en el menú o en la tabla no cierra el diálogo ni hace nada de lo que hay detrás | failed | Error: expect "Nueva cuenta" |
| AC-02 | AC-02 En la pregunta, el foco da la vuelta entre la X y «Descartar» y un clic detrás no hace nada | failed | Error: expect "¿Descartar esta entidad?" |
| AC-03 | AC-03 «Nueva cuenta» sin tocar se cierra sin preguntar con Escape, la X o «Cancelar», y el foco vuelve a su botón | failed | Error: expect "Agregar entidad" |
| AC-03 | AC-03 «Nueva entidad» sin tocar se cierra sin preguntar con Escape, la X o «Cancelar», y el foco vuelve a su botón | failed | Error: expect "Agregar entidad" |
| AC-03 | AC-03 Con una lista desplegada, el primer Escape cierra solo la lista, haya o no algo escrito | failed | Error: expect "Agregar entidad" |
| AC-03 | AC-03 Si borro todo lo escrito, el formulario vuelve a estar intacto y se cierra sin preguntar | failed | Error: click cerrar-dialogo |
| AC-03 | AC-03 Después de guardar o de descartar, el siguiente formulario abre intacto y se cierra sin preguntar | failed | Error: expect "Agregar entidad" |
| AC-04 | AC-04 Un solo espacio ya cuenta: se me pregunta, con el foco en la X, y «Descartar» no guarda nada | failed | Error: expect "¿Descartar esta cuenta?" |
| AC-04 | AC-04 Con la X o Escape vuelvo de la pregunta con todo lo escrito y elegido, y puedo guardarlo | failed | Error: expect "¿Descartar esta cuenta?" |
| AC-04 | AC-04 Cualquier campo por sí solo basta para que se me pregunte, y sigue ahí al volver | failed | Error: expect "¿Descartar esta cuenta?" |
| AC-04 | AC-04 Con «Descartar» se cierra, no se guarda nada y «Nueva cuenta» abre vacío | failed | Error: click cerrar-dialogo |
| AC-04 | AC-04 Un salto de línea en «Remitentes» cuenta como escrito y «Descartar» lo elimina | failed | Error: expect "¿Descartar esta entidad?" |
| AC-04 | AC-04 Después de un error al guardar se me sigue preguntando, y vuelvo con lo escrito para reintentar | failed | Error: expect "¿Descartar esta entidad?" |
| AC-05 | AC-05 Si el diálogo no cabe, las teclas de página y Tab mueven su contenido, el título y la X siguen a la vista y la pantalla de atrás no se mueve | failed | Error: expect "Banco 0 kgpjeiloml" |

Traceability OK: 18 tests, all with a criterion from specs/CH-022/CH-022.md.
RED confirmed: the 18 tests of @CH-022 ran and failed. Check above that each one fails for the expected reason.
```

Las razones son las esperadas: hoy el formulario reemplaza la tabla, no existen `cerrar-dialogo` ni la pregunta, Escape no cierra, el clic en el menú cambia de pantalla y nada se oscurece.

## Supuestos que necesitan decisión
| ID | Tipo | Supuesto | Propuesta |
|---|---|---|---|
| S-01 | interno | El driver no hace clic por coordenadas: «un clic fuera no lo cierra» (D-05) se prueba sobre el menú y la tabla, no sobre la zona oscurecida vacía | Prueba técnica en TASK-001 |
| S-02 | interno | `fill` no escribe dos líneas en «Remitentes» (`\n` llega literal): no se comprueba que varias líneas se conserven al volver de la pregunta | Prueba técnica en TASK-002 |
| S-03 | interno | La X no tiene texto dibujado y el driver la halla por id: no se comprueba su nombre accesible «Cerrar» | Prueba técnica en TASK-001 |
| S-04 | interno | D-11 (la tabla se queda donde estaba) no tiene criterio y no se prueba aquí: al desplazar, los botones de alta salen de la vista | Prueba técnica en TASK-002 |
| S-05 | interno | Las pruebas suponen que un `click` sobre un control de la tabla o del menú tapado responde `ok` y no hace nada (el plan solo lo dice para `nav-inicio`), y que al cerrar una lista con Escape el foco sigue en ella | Mantenerlo así en el contrato de TASK-002 |
| S-06 | visible | La historia no dice dónde queda el foco al volver de la pregunta. Ninguna prueba depende de eso | El control que lo tenía antes de la pregunta, o el primer campo |
| S-07 | visible | AC-03 pide devolver el foco al botón que abrió solo si el formulario está intacto; no dice nada tras «Descartar». No se prueba | Que también vuelva al botón; si se aprueba, ampliar AC-04 |
