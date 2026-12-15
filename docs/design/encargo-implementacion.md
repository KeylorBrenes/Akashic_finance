# Encargo de implementación · Akashic Finanzas

Reproduce en Rust y GPUI la experiencia del prototipo aprobado. Trabaja desde la raíz de este paquete. Abre primero Akashic.html a 1280 × 800 y pantallas/index.html. La referencia inicial es inicio-rosa con Papel ilustrado.

## Precedencia

1. ../akashic-finanzas-brief.md rige funcionalidad, privacidad, límites del asistente y datos. ../aki-catalogo-estados.md separa expresiones actuales de propuestas.
2. Akashic.html y pantallas/capturas rigen composición, texto de ejemplo y estados visibles. Los PNG son capturas de Chrome a escala 1. Los formularios largos usan desplazamiento. La captura de Sistema visual incluye la página completa.
3. tokens/akashic-tokens.json y web/bundle.css rigen valores y medidas. La última regla CSS aplicable a cada ancho prevalece. web/app.js sirve para estudiar interacciones. No autoriza trasladar datos ficticios, rutas de prueba ni cálculos de demostración a producción.
4. Consulta GUIA-GPUI.md, pantallas/specs, componentes y mascota/aki-manifest.json. Registra cualquier diferencia intencional con la referencia, especialmente métricas tipográficas en Windows.

## Criterios de entrega

- Comparar cada vista con sus pares rosa y velada. Conservar la lectura completa del total, de las acciones y de cada importe. Probar nombres largos, centavos, USD y datos vacíos.
- Comprobar 3 → 1 → 0 pendientes, descarte confirmado, vínculo IVA, retorno al detalle, edición, vista de garantía y chat. Las altas, bajas y cambios reales usan el servicio y gestionan errores. Sincronizar contadores entre pantallas.
- Verificar las tres opciones de fondo y el visor de Aki por clic y teclado. Probar zoom y foco. Descripciones accesibles para trazados y controles de icono.
- Garantizar que el asistente no pueda leer ni alterar cuentas. No emular una integración de correo o IA a partir de los ejemplos.
- El comparador y el catálogo son utilidades de referencia. La lógica y las pruebas necesarias para funcionalidades que faltan se definen por el brief.

Para otro agente basta con enviar el ZIP completo. No se necesitan archivos del equipo de origen.

## Producción de arte de Aki

Colección aprobada de Finanzas · 8 retratos P01–P08 y 10 chibis C01–C10. Usa los 18 PNG de akashic-design-system/mascota/final y las asignaciones de aki-produccion.json. Para F18 mostrar P02 y C09 escribiendo una carta sobre el escritorio tras 600 ms de espera. Retirar el indicador al terminar, cancelar o fallar. Las imágenes del prototipo se conservan como historial.

[Chibis aprobados](../akashic-design-system/mascota/final/chibis.html) · [Retratos aprobados](../akashic-design-system/mascota/final/index.html) · [Catálogo](../aki-catalogo-estados.md) · [Prompts](../prompts-aki-gpt-image.md) · [Selector](../Aki.html)
