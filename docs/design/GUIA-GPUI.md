# Traslado a Rust y GPUI

## Modelo de interfaz

1. Carga tokens/akashic-tokens.json una vez. Convierte RosaDeTe y Velada en colores semánticos del tema. Separa preferencias de usuario de la selección temporal de página, quincena, movimiento, diálogo y expresión. Mantén los eventos del dominio fuera del render.
2. Registra los TTF locales. Usa Cormorant SC Medium para marca, Cormorant Garamond 600 para títulos, EB Garamond regular e itálica para texto e Inter para datos. Contrasta ₡, −, › y cifras tabulares con Chrome. Si falta un glifo, define una alternativa explícita. Los WOFF2 son la referencia web. Las medidas son píxeles lógicos.
3. Incorpora PNG con alfa y SVG locales. En ornamentos/tema hay variables CSS para el navegador. Para un renderizador sin variables usa ornamentos/resueltos por tema. En los iconos de línea resuelve currentColor al token del contexto y preserva el viewBox. Mantén las letras como trazados con etiqueta accesible. Cachea la decodificación de las cuatro imágenes. No rasterices la pantalla completa.
4. Empieza con el shell y los controles compartidos. Consulta las especificaciones y los pares de referencia. Construye primero Inicio y el flujo Pendientes → detalle. Agrega después cuentas, adjuntos, chat y preferencias. Los datos de ejemplo están aislados en datos/ejemplo.json.
5. Contrasta cada estado a escala 1 a 1280 × 800. El área principal usa como máximo 1490 px. A 1150 px se reduce la navegación a 190 px, a 990 se apilan columnas y a 760 cambia la navegación a una franja. Prioriza el escritorio. No impongas un tamaño mínimo sin validar.

## Límites del prototipo

Los flujos se pueden recorrer localmente. No hay almacenamiento financiero, proveedor de identidad, API, sincronización, IA, importador, conciliación, motor de reglas, OCR, correo real ni avisos programados. La demo solo edita gastos, emplea ejemplos fijos en chat y recibos y modela una parte de los estados del negocio. Para capacidades adicionales, errores y cargas, implementar el contrato del brief y distinguir explícitamente toda vista nueva de las aprobadas. Las operaciones reales requieren claves estables, aritmética decimal, límites de acceso, validación y prevención de duplicados.

## Comprobación de fidelidad

Verificar foco, teclado y desplazamiento del editor. Comprobar que no se truncan montos al 125 % y al 150 %. Contrastar ambas paletas, respetar movimiento reducido y proporcionar equivalente textual a gráficos e ilustraciones. En el visor las flechas cambian la expresión y Escape vuelve al origen. En Cuentas usar el recordatorio local incluso si el asistente está desconectado.

## Índice de componentes

- [Botones](componentes/Button.md)
- [Campos](componentes/TextField.md)
- [Categoría](componentes/CategoryPicker.md)
- [Etiquetas](componentes/Chip.md)
- [Métrica](componentes/MetricCard.md)
- [Consumo](componentes/ProgressBar.md)
- [Distribución](componentes/Donut.md)
- [Movimiento](componentes/TransactionRow.md)
- [Cobro por revisar](componentes/PendingCard.md)
- [Alertas](componentes/Alert.md)
- [Chat](componentes/ChatPanel.md)
- [Sin pendientes](componentes/EmptyState.md)
- [Aki](componentes/Mascot.md)
- [Papel y grabados](componentes/Paper.md)
- [Diálogos](componentes/Dialog.md)
- [Caligrafía](componentes/Lettering.md)

## Recorridos

- [Navegación](pantallas/specs/00-estructura.md)
- [Resumen de quincena](pantallas/specs/01-inicio.md)
- [Bandeja de cobros](pantallas/specs/02-pendientes.md)
- [Libro mayor](pantallas/specs/03-detalle.md)
- [Cuentas y entidades](pantallas/specs/04-cuentas.md)
- [Conversación](pantallas/specs/05-chat.md)
- [Documentos](pantallas/specs/06-adjuntos.md)
- [Preferencias y catálogo](pantallas/specs/07-ajustes.md)
- [Visor de Aki](pantallas/specs/08-visor.md)
