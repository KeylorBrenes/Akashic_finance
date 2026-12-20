# US-002 / TASK-001 — Alta y consulta autenticadas

- **Depends on:** none
- **Track:** T2
- **Modelo:** estándar
- **Production budget:** 300
- **Test budget:** 180
- **Datos del rol:** direcciones sintéticas bajo example.com y bases temporales.

## Piezas y responsabilidades

- `migrations/*_create_entities.sql`: entidades con ID estable y remitentes con referencia a la entidad y unicidad global sobre el valor normalizado. Generar versión de fecha y hora.
- `finanzas-store/src/entities.rs`: consultas de alta y listado. Insertar entidad y todos los remitentes en la misma transacción. Mapear la restricción única a un conflicto con la dirección específica que se intentaba insertar.
- `finanzas-store/src/database.rs`: compartir el acceso al pool inicializado y migrado con `check`. Soltar el mutex antes de las consultas que usan el pool. Si la inicialización falla, otro intento puede volver a iniciarla.
- `finanzas-contract/src/entities.rs`: tipos del contrato; esquemas de OpenAPI detrás de la feature existente.
- `finanzas-api/src/entities.rs`: validar la solicitud, normalizar cada remitente una vez y mapear el resultado al contrato HTTP. Usar `problem::response`. Exponer GET y POST a través del router autenticado existente y anunciar ambos en OpenAPI.

## Decisiones técnicas

Validar antes de iniciar la transacción. Aceptar direcciones ASCII simples con una única arroba, parte local y dominio no vacíos, sin espacios internos ni caracteres de control. Validar etiquetas del dominio y puntos de la parte local, sin servicios externos. Normalizar con recorte de bordes y minúsculas ASCII. Detectar repeticiones en la entrada usando ese mismo valor. Para el nombre, recortar los bordes y rechazar el vacío. El tipo de ID SQL puede ser entero generado y se representa como cadena en el contrato. Usar SQLx parametrizado y las dependencias existentes. Se autoriza `proptest` del workspace como dependencia de desarrollo si hace falta declararla.

Usar los mensajes de D-04 para las validaciones comprobadas por aceptación. Los nombres de entidad admiten repeticiones.

Usar el almacén concreto existente. Dejar el worker, el parser, las cuentas y cualquier API del asistente fuera de la tarea.

## Bordes de API

Aplicar la tabla de `plan.md` completa. La capa existente autentica también los fallbacks. Con token válido, una ruta desconocida o con barra final da 404 y un método no admitido en la ruta da 405 con `Allow`. Conservar las respuestas estándar de GET para HEAD. Convertir el rechazo de extracción JSON al Problem Details del plan. Registrar causas de infraestructura sin volcar el cuerpo de la solicitud ni el token.

## Pruebas obligadas

- Extender `finanzas-api/tests/routes.rs` para comprobar forma de respuesta, bordes y registro en OpenAPI, conservando la cobertura de US-001. Revisar en especial las aserciones de rutas y esquemas.
- Ampliar la integración del almacén con una base temporal. Comprobar que dos altas concurrentes para una dirección producen una sola entidad y que el alta rechazada no deja entidad ni remitentes nuevos. Reutilizar `tests/common/mod.rs`.
- Propiedades con `proptest`: normalización idempotente, variantes ASCII de una misma dirección producen el mismo valor y la validación no entra en pánico con texto arbitrario.
- Ejecutar AC-05 y la regresión de autenticación. Los AC de escritorio se ejecutan con TASK-003.

## Presupuesto por pieza y commits

1. Migración y almacén con pruebas, 110 líneas de producción.
2. Contrato compartido, 35 líneas de producción.
3. Validación, rutas, errores y OpenAPI con pruebas, 150 líneas de producción.

Consolidar en el catálogo el alta transaccional con unicidad del remitente normalizado.
