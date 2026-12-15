# Brief del proyecto — Akashic Finanzas

Resume el brief de producto del dueño (`context/akashic-finanzas-brief.md`, local y fuera de git) y las decisiones de la incepción del 2026-12-14. Si algo cambia, se cambia aquí primero.

## Problema y oportunidad

Saber en qué se va el dinero y gastar con conciencia **sin que registrar se vuelva un segundo trabajo**. Las apps comerciales dependen de agregadores bancarios que no cubren Costa Rica, y los datos quedan en manos de terceros. La versión anterior (un monolito hecho con vibecoding que mezclaba finanzas, salud y notas) perdía correos que llegaban juntos (pago + IVA) y se descarta; sus datos se migran.

## Usuarios y actores

- **El dueño:** una sola persona en Costa Rica, maneja colones y dólares, cobra por quincena, usa varias entidades (principalmente **Wink**, luego **BCR**; BAC casi no).
- **Cliente de escritorio** (GPUI), compartido con los futuros servicios de Salud y Notas.
- **Servicio asistente** (otro repo, REL-002): habla con Finanzas solo por MCP, con permisos limitados.
- **Proton Bridge** (buzón), **BCCR** (tipo de cambio).

## Objetivos y señales de éxito

- El registro se mantiene al día con poco esfuerzo durante meses: la mayoría de los movimientos entran solos como pendientes y se aclaran en segundos.
- Las cifras son confiables sin revisarlas a mano: las calcula el código, cada cambio tiene historial, ningún correo se pierde en silencio (conteo de control).
- Los comprobantes de compra están a mano cuando hacen falta (REL-002).

## Alcance inicial

REL-001: entidades y cuentas, movimientos manuales en CRC y USD (tipo de cambio BCCR), categorías y etiquetas, worker de correos (Proton Bridge; Wink y BCR) que crea pendientes, bandeja de pendientes (aclarar/descartar), editar/anular/ligar/dividir con historial, quincena actual en Inicio, migración de los datos anteriores. Todo desde el cliente de escritorio, corriendo en la laptop.

## Fuera de alcance

Del servicio: el asistente y sus canales (Telegram, WhatsApp, Discord), Salud y Notas, la correlación entre dominios. Pospuesto (brief §11): dashboard analítico completo, embeddings, OCR, notas de voz, extracción del XML de facturas, reportes PDF/Excel, gastos compartidos, inversiones, topes por categoría, emparejar compras anunciadas.

## Releases planificados
| Release | Objetivo (lo que el usuario ya puede hacer) | Épicas que toca |
|---|---|---|
| REL-001 | Tener cuentas, movimientos manuales y los correos de Wink y BCR convertidos en pendientes, aclararlos y corregir cualquier movimiento desde el escritorio, con su historial migrado y la quincena a la vista | Configurar entidades y cuentas, Registrar movimientos, Leer correos bancarios, Aclarar pendientes, Corregir y relacionar movimientos, Ver la quincena, Traer mi historial |
| REL-002 | Que el asistente registre y aclare por él, que las correcciones se vuelvan reglas, guardar comprobantes con garantía; despliegue al VPS | Que el asistente me ayude, Categorizar y aprender, Guardar comprobantes, Personalizar el cliente |
| REL-003 | Gastar con conciencia: gasto sostenible, recurrentes, hormiga, resumen semanal, conciliación, consultas, chat en el cliente | Ver la quincena, Conciliar con el banco, Que el asistente me ayude |

El detalle está en `docs/backlog.md`.

## Restricciones

- **Principios no negociables** (brief §4): el código calcula los números; todo lo automático pasa por pendientes; reglas deterministas primero, LLM solo para lo ambiguo; ingesta idempotente; nada falla en silencio; privacidad (self-hosted, al LLM lo mínimo); independencia del servicio; todo editable con historial; cada correo es una unidad de ingesta; permisos por consumidor.
- Costa Rica: sin open banking; formatos `₡1.234.567,89` y de EE. UU.; símbolos ₡, ¢, ȼ, CRC; fechas DD/MM/AAAA; cifras fiscales en un solo módulo revisado cada enero.
- Solo los **últimos 4 dígitos** de cada cuenta (decidido).
- Quincenas fijas **1–15 y 16–fin de mes**, configurables (decidido).
- REL-001 **sin LLM** y **solo local** (decidido).
- Dirección visual aprobada: `DESIGN.md` y `docs/design/` (Rosa de té / Velada, Aki).
- Sin fecha límite: se avanza historia por historia.

## Supuestos e incertidumbres ("por definir")
| Item | Tipo | Impacto | Cómo y cuándo se resuelve |
|---|---|---|---|
| Comportamiento de Proton Bridge con UIDs y conversaciones | Incertidumbre | Alto: diseño del worker y bug de correos simultáneos | SP-001, antes de US-012 |
| Esquema y calidad de los datos de la versión anterior | Incertidumbre | Medio: US-025 | SP-002, antes de US-025 |
| Servicio web del BCCR (formato, disponibilidad, credenciales) | Incertidumbre | Medio: US-009 | Refinamiento de US-009 |
| Proveedor de LLM inicial (Claude API o local) | Por definir | Medio: REL-002 | Refinamiento de EN-002 / US-028 |
| Cómo se entera el asistente de pendientes nuevos (webhook o consulta periódica) | Por definir | Bajo en REL-001 | Refinamiento de EN-002 |
| Método del gasto sostenible (meta fija, % del ingreso u otro) | Por definir | Medio: REL-003 | Refinamiento de US-037, con el dueño |
| Formato real de los estados de cuenta exportables | Incertidumbre | Medio: REL-003 | Refinamiento de US-041 |
| Calidad de extracción de texto libre en español tico | Incertidumbre | Medio: REL-002 | Refinamiento de US-027 |
| La plataforma de prueba de GPUI alcanza para el driver de interfaz | Supuesto | Alto: aceptación de la interfaz | EN-001 (si no, se vuelve a ADR-001) |
| Infraestructura del VPS y respaldo | Por definir | Bajo en REL-001 | EN-003 |
| Orquestador en el VPS: `docker compose` o k3s (Kubernetes) | Por definir | Bajo en REL-001; el servicio se construye listo para ambos (`docs/architecture.md`) | ADR en EN-003; aprender Kubernetes cuenta como criterio |

## Riesgos iniciales
| Riesgo | Probabilidad/impacto | Mitigación o investigación |
|---|---|---|
| Correos bancarios: formato inestable, llegada simultánea | Media / alto | Corpus real de Wink y BCR (el dueño lo tiene), anonimizado; prueba obligatoria pago + IVA en el mismo segundo (US-012) |
| IMAP y MCP en Rust poco maduros | Media / medio | SP-001; MCP en REL-002 |
| GPUI y gpui-kit antes de 1.0 | Alta / medio | Versiones fijas, forks propios, verificación en Fedora + Wayland + NVIDIA más adelante |
| Driver de interfaz sin ventana | Media / alto | EN-001 lo prueba con un flujo; alternativa por accesibilidad en ADR-001 |
| Migración de datos con calidad desconocida | Media / medio | SP-002; US-025 como T3 |

## Aprobaciones
- Dueño del producto: el dueño
- PR de incepción: `spec/inception`
- Fecha/versión aprobada: —
