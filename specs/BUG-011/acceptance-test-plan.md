# Plan de pruebas de aceptación — BUG-011

Suite: `tests/acceptance/BUG-011.spec.ts` (9 pruebas). No hay `.verify`: los tres criterios se comprueban con pruebas de aceptación.

## Qué prueba cada una
| Criterio | Caso | Negativo o límite |
|---|---|---|
| AC-01 | Fin e Inicio; el menú se ve igual y en el mismo lugar (1280 px) | La primera entidad sale de la vista al final y la última al comienzo |
| AC-01 | Av Pág y Re Pág | Pulsar más allá del final o del comienzo no cambia nada |
| AC-01 | Barra: aparece sin haber desplazado, 6 px de ancho, al menos 40 de largo, y baja con Fin | Sin barra con una entidad ni en Inicio |
| AC-01 | Cambiar de pantalla deja el contenido al comienzo (D-06) | — |
| AC-02 | Tab hasta «Guardar» y guardar tras corregir; al guardar se vuelve al comienzo (D-06) | Fin y Av Pág dentro de un campo no mueven el contenido (D-03) |
| AC-02 | Tab hasta «Cancelar», Mayús+Tab hasta el primer campo, cancelar | El primer campo está fuera de la vista antes de volver; no se crea ninguna cuenta |
| AC-03 | Tab hasta la tabla, flechas derecha e izquierda (360 px) | A 1280 px, Tab pasa de «Agregar entidad» al menú |
| AC-03 | Barra horizontal antes de desplazar, y se mueve a la derecha (360 px) | Sin barra a 1280 px |
| AC-03 | Tabla más larga que la ventana: la barra está al pie de la ventana (D-08) | La última entidad no está a la vista |

Las tres pruebas que miran la imagen (barras) se saltan en Windows, donde el driver no dibuja.

## Caracterización
Ninguna prueba es solo de caracterización. Dentro de pruebas que hoy fallan, estas partes ya se cumplen y deben seguir así: no hay barra cuando todo cabe, Tab pasa de «Agregar entidad» al menú a 1280 px, y las teclas dentro de un campo no mueven el contenido.

## Cambios en pruebas de elementos aceptados (van en un commit `struct:`)
Sin cambiar ninguna afirmación, se movieron helpers a `tests/acceptance/support/`:
- `captura.ts`: `capturar`, `tema` y `sinImagen`, desde `CH-020.spec.ts`.
- `cuentas.ts`: `completar`, `Formulario`, `Cuenta` y `cuentas`, desde `US-003.spec.ts`.

Las 35 pruebas de `@US-003` y `@CH-020` siguen en verde y `aes-guard.sh --helpers` queda en OK.

## Lo que no cubren estas pruebas
- La rueda: el driver no la envía; es una prueba técnica de TASK-001.
- Inicio en una ventana baja: prueba técnica (la ventana del driver mide siempre 800 px de alto).
- Abrir un formulario con el contenido desplazado (D-06): los botones están arriba y quedan fuera de la vista, así que desde fuera no hay cómo hacerlo sin volver antes al comienzo.
- D-07 (no caben a la vez el campo y el mensaje): no hay una afirmación propia.
- El menú fijo con la ventana angosta: solo se compara a 1280 px.

## Pasos comprobados más allá del primer fallo
Hoy cada prueba se detiene en su primer fallo. Con una copia temporal (error de una línea, sin las afirmaciones de desplazamiento) los dos recorridos de AC-02 pasan contra el código actual, igual que la parte de 1280 px de AC-03. La copia se borró. Las barras y el desplazamiento solo se podrán confirmar en GREEN.

## RED confirmado
`AES_RED=1 AES_EXPECT_TIMEOUT=3000`, con los binarios compilados desde esta rama. Salida de `node ci/red-check.mjs red.json BUG-011 0 specs/BUG-011/BUG-011.md`:

```
Item: @BUG-011 | tests found: 9 | run: 9
  - [failed] AC-01 Con Fin llego a la última entidad y con Inicio vuelvo al comienzo, y el menú sigue en su lugar  →  Error: expect "Banco 7 lpeaeegomg"
  - [failed] AC-01 Con Av Pág avanzo hasta la última entidad y con Re Pág vuelvo al comienzo  →  Error: expect "Banco 7 opjnmlbgda"
  - [failed] AC-01 La barra de desplazamiento se ve mientras hay contenido fuera, acompaña el desplazamiento y no aparece si todo cabe  →  Error: barra visible sin haber desplazado (D-02)
  - [failed] AC-01 Al cambiar de pantalla después de desplazar, el contenido vuelve al comienzo  →  Error: expect "Banco 7 knakapjhph"
  - [failed] AC-02 Con Tab llego a «Guardar», que queda a la vista, y guardo la cuenta una vez corregido el dato  →  Error: expect Guardar
  - [failed] AC-02 Con Tab llego a «Cancelar», con Mayús+Tab vuelvo al primer campo y al cancelar veo el comienzo de la pantalla  →  Error: expect Cancelar
  - [failed] AC-03 Llego con Tab a la tabla que no cabe y con las flechas veo las columnas de la derecha y vuelvo; si cabe, Tab no se detiene en ella  →  Error: expect Remitentes
  - [failed] AC-03 La tabla que no cabe muestra una barra horizontal que se mueve con las flechas, y la que cabe no la muestra  →  Error: una barra horizontal antes de desplazar (D-02)
  - [failed] AC-03 Con la tabla más larga que la ventana, su barra horizontal se ve al pie de la parte visible  →  Error: barra visible sin bajar hasta el final (D-08)

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 Con Fin llego a la última entidad y con Inicio vuelvo al comienzo, y el menú sigue en su lugar | failed | Error: expect "Banco 7 lpeaeegomg" |
| AC-01 | AC-01 Con Av Pág avanzo hasta la última entidad y con Re Pág vuelvo al comienzo | failed | Error: expect "Banco 7 opjnmlbgda" |
| AC-01 | AC-01 La barra de desplazamiento se ve mientras hay contenido fuera, acompaña el desplazamiento y no aparece si todo cabe | failed | Error: barra visible sin haber desplazado (D-02) |
| AC-01 | AC-01 Al cambiar de pantalla después de desplazar, el contenido vuelve al comienzo | failed | Error: expect "Banco 7 knakapjhph" |
| AC-02 | AC-02 Con Tab llego a «Guardar», que queda a la vista, y guardo la cuenta una vez corregido el dato | failed | Error: expect Guardar |
| AC-02 | AC-02 Con Tab llego a «Cancelar», con Mayús+Tab vuelvo al primer campo y al cancelar veo el comienzo de la pantalla | failed | Error: expect Cancelar |
| AC-03 | AC-03 Llego con Tab a la tabla que no cabe y con las flechas veo las columnas de la derecha y vuelvo; si cabe, Tab no se detiene en ella | failed | Error: expect Remitentes |
| AC-03 | AC-03 La tabla que no cabe muestra una barra horizontal que se mueve con las flechas, y la que cabe no la muestra | failed | Error: una barra horizontal antes de desplazar (D-02) |
| AC-03 | AC-03 Con la tabla más larga que la ventana, su barra horizontal se ve al pie de la parte visible | failed | Error: barra visible sin bajar hasta el final (D-08) |

Traceability OK: 9 tests, all with a criterion from specs/BUG-011/BUG-011.md.
RED confirmed: the 9 tests of @BUG-011 ran and failed. Check above that each one fails for the expected reason.
```

Cada fallo es el esperado: la entidad, «Guardar», «Cancelar» o «Remitentes» no llegan a la vista, o no hay barra.

## Supuestos que necesitan una decisión
| # | Tipo | Supuesto | Propuesta |
|---|---|---|---|
| S-01 | visible | «Al pie de la parte visible» (D-08), con la tabla más larga que la ventana, significa en los últimos 32 px de la ventana: no queda un margen mayor bajo la barra | Aceptar |
| S-02 | interno | El orden de Tab es Inicio, Cuentas, «Agregar cuenta», «Agregar entidad», tabla; el foco sigue en «Cuentas» tras Enter | Aceptar: es el orden visual |
| S-03 | interno | Tras un error al guardar, el foco queda en el campo por corregir (D-07): de ahí, un Tab llega a «Guardar» | Aceptar |
| S-04 | interno | La barra se reconoce por el color `muted`. Vertical: en los últimos 16 px, de 4 a 8 columnas y al menos 38 filas. Horizontal: de 4 a 8 filas seguidas con un tramo de 36 px o más | Aceptar; si en GREEN el suavizado de los bordes no encaja, QA ajusta los márgenes |
| S-05 | interno | 40 pulsaciones de una flecha bastan para recorrer la tabla a 360 px, y 5 de Av Pág para 8 entidades | Aceptar |
| S-06 | interno | Abrir un formulario con el contenido desplazado (D-06) no se prueba desde fuera | Que TASK-001 lo cubra con una prueba técnica |
