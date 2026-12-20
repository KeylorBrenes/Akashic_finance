# US-002 / TASK-003 — Formulario de alta de entidades en escritorio

- **Depends on:** TASK-002
- **Track:** T2
- **Modelo:** estándar
- **Production budget:** 300
- **Test budget:** 140
- **Datos del rol:** entidades y direcciones sintéticas.

## Piezas y responsabilidades

- `finanzas-ui/src/cuentas/form.rs`: formulario de nombre y remitentes que reutiliza los controles de entrada de gpui-kit y los tokens de Akashic. Usar el patrón de formulario aprobado indicado en `plan.md`.
- `cuentas/{mod,view,state,texts}.rs`: integrar la transición listado → alta → listado, los mensajes y el envío asíncrono usando el cliente HTTP de TASK-002.
- `finanzas-ui-driver/src/runner.rs`: montar el mismo shell del cliente, navegar al listado, operar por IDs de controles y leer texto visible. Reutilizar la gramática existente y conservar IDs y comportamiento de Inicio.

## Interacción

| Transición | Foco y estado accesible |
|---|---|
| Abrir alta | Enfocar «Nombre». Tab recorre ambos campos y los botones en orden visual |
| Guardar | Conservar los campos y mostrar el estado de guardado. Impedir doble envío y cancelación durante la escritura |
| 422 | Conservar lo escrito, exponer el error en el estado del formulario y enfocar el campo que debe corregirse |
| 409 | Conservar lo escrito, anunciar la dirección en conflicto y enfocar «Remitentes» |
| Error de red, indisponibilidad o 2xx ilegible | Conservar los valores, exponer el mensaje del plan y enfocar «Guardar» |
| Éxito o cancelación | Regresar al listado y enfocar «Agregar entidad». En éxito anunciar el nombre registrado y mostrar la entidad devuelta |

Mantener el estado accesible montado desde que abre el formulario y visible cuando haya mensaje. Usar etiquetas nativas y foco visible en controles. Enviar una dirección por línea y descartar líneas vacías. La API es la autoridad de validación. El formulario conserva el texto original ante errores. No reintentar automáticamente.

## Pruebas obligadas y commits

- Probar transiciones de envío, conflicto, fallo genérico y éxito con el estado de la vista. Un éxito ilegible debe usar el mismo estado de error que un fallo de transporte. Probar en la vista el envío de varios remitentes en líneas distintas, con una línea vacía intercalada, y el rechazo de una dirección repetida según D-05.
- Probar los pasos de driver sobre la vista real. Ejecutar AC-01 a AC-04, además de US-001 y EN-001 para detectar cambios en Inicio. Mantener sus pruebas de aceptación sin cambios.
1. Formulario y transiciones con pruebas, 210 líneas de producción.
2. Integración del driver y pruebas, 85 líneas de producción.

Consolidar en el catálogo el formulario accesible y el patrón de preservación de entrada ante errores.
