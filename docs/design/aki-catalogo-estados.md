# Aki · Catálogo de estados y ubicación

[Ver retratos aprobados](akashic-design-system/mascota/final/index.html) · [Prompts de las ediciones realizadas](akashic-design-system/mascota/final/Prompts.md)

[Prompts completos](prompts-aki-gpt-image.md) · [Selector visual](Aki.html) · [Datos de producción](akashic-design-system/mascota/aki-produccion.json)

## 1. Identidad de producción · Atenea

La [P01 recibida](akashic-design-system/mascota/final/P01-serena.png) sustituye a los estudios como referencia para generación. Preservar peineta de lechuza y olivo, aretes de rubí en filigrana dorada, lentes redondos, lunar y broche de estrella en el lazo. La cabeza termina en el pelo. El fondo es transparente, sin adornos suspendidos. Retocar el trazo es opcional. Los chibis simplifican las joyas y mantienen sus colores y ubicación.

El prototipo aprobado contiene tres bustos provisionales y permite verlos en grande. Sigue funcionando con [su manifiesto](akashic-design-system/mascota/aki-manifest.json). La siguiente etapa de Finanzas propone **18 imágenes finales para 31 situaciones**. Los estados y sus ilustraciones pueden combinarse sin generar una imagen por pantalla, hora, saldo o tema. Las filas de abajo son una guía de implementación. P01–P08 están aprobados. [C01–C10 están aprobados](akashic-design-system/mascota/final/chibis.html).

| Retrato | Función | Chibi | Función |
|---|---|---|---|
| P01 Serena | Inicio y saludo | C01 Correo | Cobros recibidos |
| P02 Pensativa | Revisión de cobros | C02 Hora del té | Bandeja vacía |
| P03 Alegre | Bandeja al día y metas | C03 Lupa | Búsqueda y revisión |
| P04 Empática | Diferencia, incidencia o exceso | C04 Listo | Confirmación discreta |
| P05 Atenta | Escucha en el chat | C05 Archivo | Adjuntos y garantías |
| P06 Explicando | Resumen y explicaciones | C06 Reloj | Próximos vencimientos |
| P07 Orgullosa | Cierre y progreso confirmado | C07 Estrella | Celebración puntual |
| P08 Nocturna | Saludo nocturno | C08 Vínculo | Propuesta de ligar movimientos |
| — | — | C09 Escribiendo | Procesamiento en chat |
| — | — | C10 Pausa | Fallo de conexión |

## 2. Composición y reparto

En presencia completa, usa un retrato principal y como máximo un chibi contextual visible a la vez. El retrato expresa el tono y el chibi identifica la tarea. Una ilustración nunca bloquea el acceso a un botón ni comunica por sí sola un estado. Reserva un espacio estable para el arte y mantén el orden de lectura.

| Vista | Retrato de reposo | Integración propuesta |
|---|---|---|
| Inicio | P01, P08 de noche | Mantener la composición con libros. Si hay un vencimiento, C06 ocupa el sitio del icono de la sección de cobros. Si gana el evento de gastos hormiga, C03 sustituye la taza. Una sola de estas dos ubicaciones se activa. |
| Pendientes | P02 | C01 sustituye al sobre decorativo en el resumen de pendientes de Inicio o abre la bandeja en su margen. Con una sugerencia activa, C08 aparece en el espacio de ayuda. No repetirlo por fila. |
| Pendientes vacío | P03 al terminar | C02 sustituye a la naturaleza muerta del centro. Mantener el saludo, el rótulo de pluma y la navegación. Volver a P01 en visitas posteriores sin novedades. |
| Transacciones y detalle | P02 | C03 en búsqueda vacía o revisión. C04 en una confirmación breve fuera de la tabla. En edición, mantener despejados todos los campos. |
| Adjuntos | P02 | C05 en el vacío. C06 junto a una garantía próxima. C04 sustituye temporalmente la ayuda al guardar. |
| Chat | P05 | Mostrar C09 escribiendo en el escritorio junto a «Escribiendo…» tras 600 ms. Al responder, retirar el indicador. Mantener uno solo y evitar avatares repetidos por burbuja. |
| Cuentas | P01 estática | Ningún chibi reactivo. La frase de privacidad es local e invariable. El asistente no recibe cuentas, saldos ni eventos de esta vista. |
| Ajustes | P01 | Selector de presencia con muestra local opcional. No enviar datos a la IA. |
| Sistema visual | P03 | Galería de referencia. Mostrar juntos los recursos disponibles solo aquí y en el visor. |

Tamaños sugeridos en píxeles lógicos a 1280 × 800. Conservar el retrato de Inicio y la caja interior de 146 × 162. Chibi de sección entre 56 y 72, de confirmación entre 48 y 56, y de vacío entre 128 y 160. Separación de 12 px respecto del texto. En poco espacio quitar primero el chibi. No reducir el importe ni estrechar los controles para hacerle sitio. En diálogos y en el visor se suspende la reacción de fondo.

## 3. Los 21 eventos de Finanzas

| ID y evento | Cuándo | Vista y ubicación | Busto | Chibi | Prioridad | Mensaje de ejemplo |
|---|---|---|---|---|---:|---|
| F1 · saludo | Abres Finanzas (cambia por hora: mañana, tarde, noche) | inicio · Al entrar | P01 | — | 10 | Buenas noches. ¿Revisamos la quincena? |
| F2 · en_rango | El gasto de la quincena va dentro del rango sostenible (C8) | inicio · Resumen | P01 | — | 20 | El gasto está dentro del rango. |
| F3 · meta_cumplida | Se cumple una meta de ahorro o se cierra la quincena por debajo del rango | inicio · Meta confirmada | P03 | C07 | 65 | ¡Llegaste a tu meta! |
| F4 · dia_de_pago | Se registra el ingreso de la quincena | inicio · Confirmación del ingreso | P07 | C04 | 55 | Se registró tu pago. |
| F5 · sin_pendientes | No hay registros pendientes (C17) | pendientes · Centro del estado vacío | P03 | C02 | 49 | Todo al día. Es hora de tomar un té. |
| F6 · pendientes | Hay de 1 a 9 pendientes | pendientes · Margen de la bandeja | P02 | C01 | 40 | ¿Revisamos los cobros que llegaron? |
| F7 · muchos_pendientes | Hay 10 pendientes o más | pendientes · Margen de la bandeja | P04 | C01 | 45 | Podemos revisarlos uno por uno. |
| F8 · gasto_inusual | Gasto muy por encima de lo normal en un comercio o categoría | detalle · Aviso del movimiento | P04 | C03 | 85 | Este importe se sale de lo habitual. ¿Lo revisamos? |
| F9 · sobre_rango | El gasto superó el rango sostenible de la quincena | inicio · Resumen de quincena | P04 | — | 80 | El gasto pasó del rango previsto. Veamos qué cambió. |
| F10 · cobro_subio | Una suscripción cobró más que antes (C9), o hay un cargo duplicado o una comisión | detalle · Aviso del movimiento | P02 | C03 | 82 | Este cobro merece una revisión. |
| F11 · gastos_hormiga | La regla de gastos hormiga encuentra un patrón (C10) | inicio · Resumen de gastos pequeños | P06 | C03 | 40 | Estas compras pequeñas se han ido sumando. |
| F12 · cobro_proximo | Un recurrente vence en ≤ 3 días o una prueba gratis está por terminar (C9) | inicio · Junto al título de próximos cobros | P01 | C06 | 50 | Hay un cobro cerca. |
| F13 · correo_desconocido | El worker no reconoció un correo bancario (principio 5) | pendientes · Aviso de clasificación | P02 | C03 | 75 | No pude identificar este correo. ¿Me ayudas? |
| F14 · garantia_por_vencer | Una garantía vence pronto (C18) | adjuntos · Aviso de garantía | P02 | C06 | 70 | Una garantía está por vencer. |
| F15 · conciliacion_ok | El estado de cuenta cuadra (C12) | detalle · Resultado de conciliación | P07 | C04 | 60 | Los movimientos coinciden. |
| F16 · conciliacion_no | El estado de cuenta no cuadra | detalle · Resultado de conciliación | P04 | C03 | 90 | Queda una diferencia por revisar. |
| F17 · resumen | Resumen semanal (C11) | chat · Cabecera del resumen | P06 | — | 35 | Este es el resumen de tu semana. |
| F18 · pensando | El asistente está procesando una consulta | chat · Indicador de respuesta | P02 | C09 | 55 | Escribiendo… |
| F19 · racha | 7 días seguidos con el registro al día | inicio · Hito semanal | P07 | C07 | 60 | Ya llevas siete días al día. |
| F20 · sin_conexion | La API o el asistente no responden | global · Mensaje de conexión | P04 | C10 | 100 | No hay conexión. Puedes volver a intentarlo. |
| F21 · noche | Abres Finanzas después de las 10 p. m. | inicio · Saludo después de las 22 h | P08 | — | 15 | Buenas noches. Vamos con calma. |

## 4. Diez situaciones de interfaz

| ID y evento | Cuándo | Vista y ubicación | Busto | Chibi | Prioridad | Mensaje de ejemplo |
|---|---|---|---|---|---:|---|
| U1 · buscar_sin_resultados | La búsqueda termina sin coincidencias | detalle · Vacío de búsqueda | P02 | C03 | 48 | Prueba con otro comercio o fecha. |
| U2 · proponer_vinculo | El servicio ofrece ligar dos movimientos | pendientes · Sugerencia de vínculo | P02 | C08 | 65 | ¿Ligamos estos dos movimientos? |
| U3 · guardado | La escritura se confirmó en el servicio | detalle · Confirmación breve | P07 | C04 | 46 | Movimiento guardado. |
| U4 · sin_adjuntos | La lista de documentos cargó vacía | adjuntos · Vacío de documentos | P01 | C05 | 42 | Aquí puedes guardar tus comprobantes. |
| U5 · adjunto_guardado | El archivo quedó asociado | adjuntos · Confirmación breve | P07 | C04 | 47 | Comprobante guardado. |
| U6 · escuchando | Hay texto en el editor del chat, sin enviar | chat · Cabecera, sin leer el borrador | P05 | — | 22 | Te escucho. |
| U7 · preferencias | El usuario abre Ajustes | ajustes · Cabecera | P01 | — | 10 | Elige cómo quieres ver tu espacio. |
| U8 · privacidad | Se abre Cuentas, sin consultar sus datos | cuentas · Cabecera estática | P01 | — | 110 | Tus cuentas son privadas. No tengo acceso a ellas. |
| U9 · cargando | Aún no se conoce el resultado de la consulta | global · Mostrar progreso, nunca un vacío falso | P02 | — | 95 | Cargando… |
| U10 · error_guardado | El servicio rechaza o no confirma el guardado | global · Mensaje de error junto a la acción | P04 | C10 | 98 | No pude confirmar el guardado. Revisa el estado antes de reintentar. |

## 5. Reglas para el agente de UI

1. El servicio confirma los eventos del negocio. La interfaz conoce navegación, presencia, carga, error y foco. No deducir una meta, cobro anómalo o saldo a partir del texto del chat. Cuentas utiliza solo U8, incluso sin conexión.
2. Seleccionar eventos vigentes de la vista más los globales. F6 y F12 también pueden mostrarse en los resúmenes visibles de Inicio. Con datos desconocidos o fallo de carga, omitir señales basadas en esos datos. Nunca disparar F5 porque una petición falló. F5, F6 y F7 se excluyen entre sí.
3. Gana la mayor prioridad numérica. En empate, elegir el evento más reciente y luego el ID en orden estable. Usar el retrato y el chibi de la misma fila. No sumar celebraciones a una advertencia. Sin evento válido, usar el retrato de reposo. F21 cambia solo el saludo de reposo después de las 22 h locales, independientemente del tema elegido. De día adaptar el texto de F1 a la hora.
4. Al atender un pendiente y quedar cero, F5 prevalece sobre la confirmación breve de guardado. En Chat, presentar F18 solo si la espera supera 600 ms. Retirar al completar, cancelar o fallar. U3 y U5 duran unos 2,5 s. F3, F4, F15 y F19 se muestran una vez por identificador de evento confirmado, durante 4 s. Conservar el mensaje funcional y el historial aunque se retire el arte. No repetir la celebración al navegar.
5. Tres niveles propuestos. **Completa** usa el reparto anterior. **Discreta** conserva un retrato sereno pequeño o un chibi de vacío, sin reacciones simultáneas. **Apagada** retira el arte de Aki y su visor, manteniendo texto, acciones y avisos. Desvanecer cambios durante 200 ms, sin bucles. Con movimiento reducido, sustituir al instante. Los chibis redundantes son decorativos. Dar nombre accesible al visor y anunciar los cambios importantes solo una vez.
6. El visor de retratos permite explorar variantes disponibles sin cambiar la lógica del evento. Una selección manual no provoca una celebración ni modifica los datos. Mantener el foco al cerrar.
7. Cargar solo recursos aprobados y existentes. La primera tanda contiene P01–P04 y C01–C05. Si aún falta P05 o P08, usar P01. P06 usa P02 y P07 usa P03. C07 puede sustituirse por C04. Si falta otro chibi, conservar el icono o el texto actual. Sin retratos finales, usar las reservas del prototipo indicadas en el JSON. No anunciar un recurso pendiente como disponible.

### Pruebas de aceptación

- Tres pendientes, uno y cero. Comprobar el singular, la desaparición del contador y C02. Un error en la carga muestra U10 o F20 en vez de la celebración.
- F9 junto a F3 en Inicio debe mostrar P04 sin estrella. La meta sigue en el historial.
- F13 y F6 en Pendientes deben mostrar P02 con C03. Al resolver el correo vuelve C01 si aún hay pendientes.
- Un guardado de archivo seguido de un error debe retirar C04 inmediatamente. Nunca mostrar éxito antes de la confirmación.
- En Cuentas probar desconexión y presencia apagada. La privacidad se mantiene con y sin imagen. Cambiar de tema no modifica el evento.
- Verificar en ambos temas el modo reducido, teclado, importes largos y carpetas de imágenes incompletas.

## 6. Otros módulos (esbozo para después)

Estas ideas corresponden a módulos futuros. Para el inicio y el chat de Finanzas rige la sección 2.

**General, atuendo base:**

| Estado | Expresión |
|---|---|
| `saludo_mañana`, `saludo_tarde`, `saludo_noche` | acogedora (mañana con luz cálida, noche con estrellas suaves) |
| `pensando` | pensando |
| `escuchando` | atenta, mano junto al oído (mientras el usuario escribe) |
| `listo` | sonrisa con un pequeño check |
| `error` | disculpándose |
| `bienvenida` | ilustración completa, saludando con la mano |

**Salud, atuendo de enfermera:**

| Estado | Se activa cuando… | Expresión |
|---|---|---|
| `buen_sueño` | Dormiste dentro de tu rango | acogedora con una luna pequeña |
| `poco_sueño` | Dormiste mal varias noches | preocupada, ofreciendo una manta o té |
| `gym_racha` | Racha de entrenamientos | celebrando con mancuernas pequeñas |
| `hidratacion` | Recordatorio de agua | ofreciendo un vaso de agua |
| `pasos_meta` | Llegaste a la meta de pasos | feliz con estrellas y una zapatilla |
| `pausa_activa` | Mucho tiempo sentado | estirándose, guiño |
| `chequeo` | Revisión de datos | con la tabla y el estetoscopio, explicando |

**Pomodoro, atuendo de descanso:**

| Estado | Expresión |
|---|---|
| `enfocada` | concentrada, leyendo, con el reloj de arena |
| `descanso_corto` | estirándose con té |
| `descanso_largo` | descansando en un cojín |
| `sesion_completa` | celebrando con estrellas |
| `distraida` | puchero juguetón señalando el reloj (nunca regaño) |
| `racha_dia` | orgullosa, cuatro estrellas pequeñas |

**Notas, atuendo de bibliotecaria:**

| Estado | Expresión |
|---|---|
| `nota_nueva` | escribiendo con pluma en el libro luminoso |
| `conexion` | sonriendo mientras dos páginas se unen con un hilo de luz |
| `contradiccion` | pensativa, sosteniendo dos páginas, una en cada mano |
| `repaso` | explicando con una tarjeta de estudio |
| `biblioteca_vacia` | acogedora junto a un estante vacío |

Las mismas reglas de la sección 5 aplican en todos los módulos.
