# US-002 / TASK-002 — Navegación y consulta de entidades

- **Depends on:** TASK-001
- **Track:** T2
- **Modelo:** estándar
- **Production budget:** 290
- **Test budget:** 110
- **Datos del rol:** entidades y direcciones sintéticas.

## Piezas y responsabilidades

- `finanzas-ui/src/api/entities.rs`: cliente HTTP de GET y POST con los DTO compartidos, token leído por operación y decodificación de éxitos y problemas. Ejecutar E/S fuera del hilo de interfaz.
- `finanzas-ui/src/cuentas/{mod,view,state,texts}.rs`: estado y vista para consultar y mostrar entidades. Reutilizar los tokens de `akashic-ui`, el patrón de estado puro de Inicio y las referencias de `plan.md`.
- `finanzas-ui/src/shell.rs` y `akashic-desktop/src/main.rs`: navegación compartida por Inicio y «Cuentas y entidades». Montar Inicio como pantalla inicial; activar el listado desde la navegación.

## Interacción

| Transición | Foco y estado accesible |
|---|---|
| Entrada a Cuentas | Tras activar la navegación, foco en el destino seleccionado. Mostrar y exponer como estado la carga mientras se consulta |
| Consulta correcta | Mantener foco y mostrar nombre y remitentes. Exponer el estado vacío si el arreglo está vacío |
| Consulta fallida | Mostrar error en el estado y ofrecer «Reintentar» por teclado y clic. Enfocar ese control |
| Reintento | Mantener el foco durante el reintento. Al retirar el control tras el éxito, devolverlo a la navegación de Cuentas |

Usar la semántica nativa de GPUI, con un estado por zona desde su montaje. Mostrar foco de los controles interactivos. Probar respuesta correcta, token ausente o rechazado, conexión fallida y cuerpo inesperado. Sin reintentos automáticos. El formulario operativo se incorpora con TASK-003.

## Pruebas obligadas y commits

- Mantener las etiquetas, controles y comportamiento de Inicio que comprueban EN-001 y US-001. Ejecutar su regresión desde el punto de entrada existente.
- Probar el cliente contra servidor local de prueba, reutilizando cuando corresponda el ayudante HTTP de `api/health.rs`. Probar transiciones del listado sin ventana y la navegación con el soporte de GPUI.
1. Cliente HTTP con pruebas, 75 líneas de producción.
2. Consulta, listado y navegación real con pruebas, 205 líneas de producción.
