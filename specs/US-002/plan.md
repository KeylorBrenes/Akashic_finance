# Plan técnico — US-002

- **Historia:** [US-002](US-002.md)
- **Contorno estructural:** `aes-outline.sh origin/dev` en `f207e98`, crates de API, almacén, cliente, escritorio y driver.
- **ADR aplicables:** [ADR-001](../../docs/adr/ADR-001-stack.md) y [ADR-002](../../docs/adr/ADR-002-lector-de-correos.md).

## Contrato HTTP

Las dos operaciones usan `/api/entities` y la autenticación del router existente. Los nombres del contrato son `name` y `senders`. Una entidad devuelta tiene `id` estable (cadena), `name` (cadena) y `senders` (arreglo de cadenas). Una alta recibe solo `name` y `senders`. El nombre se guarda sin espacios de borde y conserva su escritura. Las direcciones se guardan normalizadas en minúsculas y sin espacios de borde. La comparación y la unicidad usan el mismo valor normalizado.

| Operación o condición | Respuesta |
|---|---|
| `GET /api/entities` | 200 con arreglo de entidades, vacío si todavía no hay datos |
| `POST /api/entities` válido | 201 con la entidad registrada |
| Nombre vacío, arreglo vacío, dirección inválida o repetida dentro de la misma solicitud | 422 Problem Details con `type` que termina en `/invalid-entity` y `detail` en español que identifica el problema |
| Dirección que pertenece a otra entidad | 409 Problem Details con `type` que termina en `/sender-conflict` y `detail` que incluye la dirección normalizada en conflicto |
| JSON ilegible o de forma incorrecta | 400 Problem Details |
| Escritura o consulta indisponible | 503 Problem Details con mensaje genérico al cliente |
| Token ausente o incorrecto | 401 Problem Details de US-001 con `WWW-Authenticate: Bearer` |
| Ruta desconocida o barra final con token válido | 404 Problem Details del router |
| Método no admitido con token válido | 405 Problem Details del router |

La validación de direcciones admite direcciones ASCII simples de buzón, sin nombres descriptivos, espacios internos ni listas dentro de una dirección. No comprueba la existencia del buzón. Se publica el contrato por OpenAPI con seguridad Bearer. La escritura de entidad y remitentes es una sola transacción. Una restricción única sobre la dirección normalizada resuelve conflictos incluso con altas concurrentes.

## Contrato de escritorio y driver

- «Cuentas y entidades» se abre desde la navegación. Muestra nombre y remitentes de cada entidad y la acción «Agregar entidad». Si la consulta falla muestra un error y «Reintentar».
- «Agregar entidad» abre el formulario con «Nombre», «Remitentes» (una dirección por línea), «Guardar» y «Cancelar». Las líneas vacías son separadores y se ignoran. Una lista resultante vacía se rechaza. «Cancelar» vuelve al listado.
- Guardar muestra errores en el formulario. El error de conflicto incluye la dirección y conserva todo lo escrito. El mensaje ante indisponibilidad es «No pude guardar la entidad. Intentá de nuevo.». El éxito vuelve al listado y muestra la entidad guardada. Mientras se guarda se evita un segundo envío.
- Driver GPUI: `goto cuentas`, `click agregar-entidad`, `fill entidad-nombre "<valor>"`, `fill entidad-remitentes "<valor>"`, `click guardar-entidad`, `click cancelar-entidad` y `expect "<texto visible>"`. Para varias direcciones una prueba de API puede enviar directamente el arreglo. Los pasos de escritorio usan los controles de la vista real.
- Referencias visuales locales, legibles desde los worktrees por ruta absoluta: `/run/media/phaethon/ADATA/Proyectos/Akashic/Akashic_finance/context/akashic-design-system/pantallas/capturas/` (`cuentas-{rosa,velada}.png` y `cuenta-nueva-{rosa,velada}.png`). La decisión D-01 adapta el patrón del formulario y la tabla de las referencias al alta de entidades.

## Corte vertical

1. Migración, almacenamiento, DTO y API. AC-05 usa las rutas reales con la protección de US-001.
2. Cliente HTTP, navegación, formulario, listado y driver. AC-01 a AC-04 comprueban el flujo visible. Para AC-04 se puede simular una API local que admite la consulta y devuelve 503 al guardar, con un puerto asignado por el sistema. La atomicidad se comprueba también en integración del almacén.

## Riesgos

- El rechazo de un remitente en conflicto debe revertir toda la transacción.
- Las pruebas nuevas deben confirmar RED por las rutas o vistas ausentes. La protección general existente no debe quedar como un test nuevo que ya pase en RED.
