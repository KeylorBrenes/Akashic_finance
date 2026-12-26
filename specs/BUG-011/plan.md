# Plan técnico — BUG-011

Para los agentes. Se borra al cierre.

## Contrato de la interfaz
| Tipo | Definición |
|---|---|
| Driver, tecla nueva en `press` | `pageup`, `pagedown`, `home`, `end`, `left`, `right`. Hoy responden `FAIL … control o tecla no disponible`; las agrega TASK-001 |
| Driver, `expect` / `absent` / `shot` | Ya cuentan solo el texto que se ve dentro de la ventana y de su contenedor: un texto fuera de la vista es `absent` |
| Driver, `click <id>` | Ya falla con «no está visible» si el control está fuera de la vista |
| Ventana | 800 px de alto siempre; el ancho, con `--width` |
| Barra vertical | Pulgar del color `muted` de `akashic-tokens.json`, de 6 px, pegado al borde derecho del contenido (dentro de los últimos 16 px de la ventana). Ausente si todo cabe |
| Barra horizontal de la tabla | El mismo pulgar, al pie de la parte visible de la tabla. Ausente si la tabla cabe |
| Ids que ya existen | `nav-inicio`, `nav-cuentas`, `agregar-cuenta`, `agregar-entidad`, `cuentas-tabla`, `cuenta-*`, `entidad-*`, `guardar-*`, `cancelar-*` |

## Para QA
- **RED por la razón correcta:** hoy el driver rechaza las teclas nuevas. Una prueba no debe fallar por eso, sino porque el contenido no aparece: enviar esas teclas sin exigir `ok` (`Cliente.enviar`) y afirmar lo que se ve después.
- Cada prueba afirma primero que reproduce el defecto: el contenido está fuera de la vista (`absent`) antes de desplazar.
- El menú fijo: `Inicio` y `Cuentas` siguen visibles tras Fin, y su posición no cambia (por la captura, o pulsándolos).
- La barra se comprueba en la captura, con el color del token, como en `CH-020.spec.ts`; no en Windows. Hay que comprobar los dos lados: aparece cuando no cabe y no está cuando cabe. Un texto `muted` también tiene ese color: mirar solo la franja de la barra, donde no hay texto.
- La rueda no se puede enviar por el driver: la cubre una prueba técnica de TASK-001.
- AC-02: a 360 px, un error largo («Revisá esta dirección: …» con una dirección larga e inválida) deja «Guardar» fuera de la vista. El mismo caso debe probar el regreso al primer campo con Mayús+Tab.
- AC-03, a 360 px y a 1280 px: a 1280 la tabla cabe y Tab va de «Agregar entidad» a `nav-inicio`, como hoy.

## Corte vertical
Solo interfaz: `akashic-ui` (contenedor), `finanzas-ui` (Shell, Inicio, Cuentas) y el driver (teclas). Nada en el servidor.

## Tareas
| ID | Resultado | Criterios | Depende de | Producción | Superficie |
|---|---|---|---|---|---|
| TASK-001 | El contenido se desplaza a lo alto y el foco queda a la vista | AC-01, AC-02 | none | 230 | `TASK-001.scope` |
| TASK-002 | La tabla de cuentas se desplaza a lo ancho con barra y teclado | AC-03 | TASK-001 | 90 | `TASK-002.scope` |

TASK-002 usa la barra y el contenedor de TASK-001: se apila sobre su rama en cuanto el programador termine.

## Riesgos
- Que el contenedor cambie el alto de la tarjeta cuando todo cabe: lo comprueban las capturas de CH-020 y una prueba técnica.
- Que la rueda sobre la tabla la mueva a lo ancho en lugar de mover la pantalla: prueba técnica.

## Riesgo y comprobaciones independientes
- `aes-risk.py`: sin señales sobre el diseño; `high` con las pruebas de QA en el diff, por palabras de helpers movidos (`currency`, `moneda`). Se conserva el nivel más alto: hubo tres pasadas adversariales. Se repite sobre el diff final.
- Pasadas (`claude-sonnet-5-6`, esfuerzo medio, sin herramientas): 7, 5 y 6 propuestas. Originales en `.aes/items/BUG-011/adversarial/`. Tres resultados en disputa, resueltos con la versión del revisor, que precisa la del diseñador sin contradecirla: teclas con modificador desde la mitad (C-01), formulario que de verdad no cabe (C-02), y no afirmar en qué columna queda la tabla al volver a angostarse, porque no está definido (C-09).
- Lo que ya cubre la aceptación no se repite. El resto necesita la rueda o cambiar el tamaño de la ventana, que el driver no ofrece: son pruebas técnicas, C-01 a C-07 en TASK-001 y C-08 y C-09 en TASK-002.
- Secuencias contra un modelo y mutación: no hay reglas de negocio ni estado persistido. El único estado es el desplazamiento, acotado por la biblioteca.
- Fuzzing: no aplica, no hay analizadores ni entradas externas.
- Propiedad: ninguna de negocio. El desplazamiento lo acota la biblioteca; el cálculo propio, «mover lo mínimo para que un rectángulo quepa», es una función pura, probada sobre una cuadrícula de posiciones (TASK-001; sin `proptest`, que `akashic-ui` no declara).

## Para consolidar al cierre
- Catálogo: contenedor con desplazamiento y foco a la vista. Mapa de funcionalidades: quitar las dos notas de BUG-011.
