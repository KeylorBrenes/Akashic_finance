# Plan técnico — CH-022

Para los agentes. Se borra al cierre.

- **Contorno usado:** `origin/dev` en `ec7cce5`, más un prototipo desechable (fuera del repositorio) sobre ese commit.

## Contrato de la interfaz
| Tipo | Definición |
|---|---|
| Ids que se conservan | `agregar-cuenta`, `agregar-entidad`, `cuenta-*`, `entidad-*`, `guardar-*`, `cancelar-*`, `cuenta-estado`, `entidad-estado`, `nav-*`, `contenido` |
| Ids nuevos | `cerrar-dialogo` (la X, nombre accesible «Cerrar»), `descartar-cambios` (botón «Descartar»), `dialogo` (la zona del diálogo que se desplaza) |
| Orden de Tab, formulario | X, campos en el orden de hoy, Guardar, Cancelar, y otra vez X. Al abrir, el foco está en el primer campo |
| Orden de Tab, pregunta | X (foco inicial), Descartar, y otra vez X |
| Textos nuevos | «¿Descartar esta cuenta?», «¿Descartar esta entidad?», «Se pierde lo que escribiste.», «Descartar» |
| Medidas | Diálogo de 490 px de ancho o el de la ventana menos 32; alto máximo el de la ventana menos 32; fondo `card`, borde `gold` de 1 px, radio 13. Fondo oscurecido `#2a142563` sobre toda la ventana |
| Driver | Sin pasos nuevos |

## Para QA
- El driver no lee el contenido de un campo de texto: `expect` no lo encuentra. Lo escrito se comprueba guardando después y leyendo la API, o comparando capturas. Lo elegido en una lista sí es texto.
- El texto de la tabla y del menú sigue contando como visible con el diálogo encima (`expect "Agregar cuenta"` pasa). Que el diálogo está abierto se sabe por `Guardar` o por el título.
- El oscurecimiento se comprueba en la captura, no en Windows: el color de una zona lisa del menú y del fondo, lejos del diálogo, es el del token mezclado con `#2a142563` (alfa 0x63/0xff). Tolerancia de 2 por canal.
- `click nav-inicio` con el diálogo abierto responde `ok` (el control está dibujado) y no navega.
- Lo mismo vale para cualquier control tapado de la tabla o del menú (S-05). Tras cerrar una lista con Escape, el foco sigue en ella.
- RED: hoy `cerrar-dialogo` no existe y Escape no hace nada. Que cada prueba falle por lo que afirma y no por un binario ausente: compilá antes `finanzas-server` y `finanzas-ui-driver` en el worktree.
- **Pruebas de otros ítems que este cambio rompe:** `US-003.spec.ts` (AC de «Cancelar» tras llenar el formulario, hacia la línea 355) y `BUG-011.spec.ts` (AC-02 de «Cancelar»). Con el cambio aparece la pregunta. Dejalas neutrales, verdes hoy y después: tras cancelar, si aparece «Descartar», pulsarlo, con un ayudante en `support/`. Buscá otras: cualquier `cancelar-*` o «Cancelar» con datos escritos.

## Corte vertical
Solo interfaz: `akashic-ui` (el diálogo) y `finanzas-ui` (Cuentas). Nada en el servidor ni en el driver.

## Tareas
| ID | Resultado | Criterios | Depende de | Producción | Superficie |
|---|---|---|---|---|---|
| TASK-001 | El componente de diálogo, con foco, Escape y desplazamiento propios | `none` (pruebas técnicas) | none | 170 | `TASK-001.scope` |
| TASK-002 | Los dos formularios en el diálogo, con la pregunta antes de descartar | AC-01 a AC-05 | TASK-001 | 150 | `TASK-002.scope` |

Las superficies no se cruzan. TASK-002 se apila sobre TASK-001 en cuanto su programador termine.

## Riesgos
- Enter: el diálogo de `gpui-base` se queda con la tecla y los botones de adentro no responden. Comprobado en el prototipo, con la solución en la nota de TASK-001.
- Lista desplegable: se dibuja debajo del diálogo si no lleva más prioridad. Comprobado en el prototipo.

## Riesgo y comprobaciones independientes
- Pasadas adversariales (`claude-sonnet-5-6`, esfuerzo medio, sin herramientas): 12, 8 y 10 propuestas en unos 75 s, ninguna en disputa. Originales en `.aes/items/CH-022/adversarial/`. El destino de cada caso C-NN está en `acceptance-test-plan.md`; C-11, C-20, C-21, C-23, C-24 y C-30 son pruebas técnicas de TASK-002.
- Las 18 pruebas de aceptación y la regresión de los otros ítems (75) pasaron contra el prototipo desechable: se pueden poner en verde tal como están escritas.
- `aes-risk.py` en el diseño: `medium`, señal `validation`; pide pasadas adversariales y propiedades. Con las pruebas de QA en el diff sube a `high` por palabras de los ayudantes (`money`, `boundary`); se conserva el nivel más alto. Se repite sobre el diff final.
- Propiedad: «intacto» equivale a que todos los datos que se enviarían estén vacíos, para cualquier combinación de campos (`proptest` en TASK-002, sobre una función pura).
- Secuencias: abrir, escribir, pedir cerrar, volver, descartar y guardar, comparadas con un modelo de tres estados (cerrado, formulario, pregunta). TASK-002.
- Mutación: la decide el verificador sobre la regla de «intacto» y las transiciones, con copia desechable.
- Fuzzing: no aplica; no hay analizadores ni entradas externas nuevas.

## Para consolidar al cierre
- Catálogo: el diálogo y cómo se usa; actualizar la fila «Un solo formulario abierto a la vez». Mapa de funcionalidades: altas en diálogo. Historia BUG-011 D-06: reemplazada en parte (D-11).
