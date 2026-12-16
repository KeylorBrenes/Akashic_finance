# ADR-002: Lector de correos contra Proton Bridge (IMAP)

- **Estado:** Propuesto (lo acepta el dueño al aprobar el cierre de SP-001)
- **Fecha:** 2026-12-15
- **Responsable:** orquestador
- **Aprobador:** el dueño

## Contexto
US-012 construye el lector de correos del worker: cada correo nuevo del buzón se guarda tal como llegó y ninguno se pierde, aunque lleguen juntos (brief §6). SP-001 midió cómo se porta Proton Bridge desde Rust; la evidencia está en [docs/spikes/SP-001.md](../spikes/SP-001.md). Lo que importa para el diseño:
- el certificado de Bridge es autofirmado con `CA:TRUE`;
- el UIDVALIDITY se mantiene al reconectar y al reiniciar Bridge;
- el orden de los UID no es el de las fechas;
- un mismo correo aparece en varios buzones con UIDs distintos;
- los pares del mismo segundo de Wink comparten remitente y encabezado Date, pero tienen UID y Message-ID propios;
- Bridge anuncia IDLE y no anuncia CONDSTORE;
- `\Recent` está en todos los correos.

## Decisión
1. **Cliente.** `async-imap` 0.11 sobre Tokio, con STARTTLS sobre `tokio-rustls`.
   - TLS con el **certificado de Bridge fijado**: se acepta solo el certificado exportado, byte a byte, y se validan las firmas del handshake. No se usa como raíz, porque webpki lo rechaza por ser `CA:TRUE`.
   - El usuario, la ruta del archivo de la contraseña, la ruta del certificado y la dirección IMAP son variables de entorno; nada en el repositorio.
   - En `UID FETCH` se lee y se comprueba la respuesta etiquetada final: `async-imap` la descarta, y un `NO` del servidor parece "no hay correos".
   - Todo va detrás del adaptador de buzón de la arquitectura, para que Gmail u Outlook vengan después.
2. **Un solo buzón, configurable: la carpeta de los bancos** (hoy `Folders/Finanzas`, donde un filtro de Proton deja los de Wink). No se lee INBOX + etiquetas + All Mail: el mismo correo tendría un UID distinto en cada uno y se leería varias veces.
3. **Cursor por buzón en la base:** `(buzón, UIDVALIDITY, último UID guardado)`.
   - Lo nuevo es `UID FETCH <último+1>:*`, descartando los UID menores que `último+1` (RFC 3501: `n:*` siempre trae el último).
   - El cursor avanza **después** de guardar en la base, en la misma transacción que los correos.
   - **Si el UIDVALIDITY cambia** (una resincronización completa de Bridge, no observada todavía): se relee toda la carpeta y la deduplicación por Message-ID evita duplicados.
4. **El orden de los UID no se usa como orden de fechas.** La sincronización inicial de Bridge numera del más nuevo al más viejo. Donde importe el orden (primera importación, informes), se ordena por INTERNALDATE.
5. **Clave de deduplicación: el Message-ID**, con restricción `UNIQUE` en la tabla de correos recibidos. Estuvo presente y fue distinto en 944 de 944 correos de Wink.
   - Si un correo no trae Message-ID, la clave es el SHA-256 del correo crudo.
   - **Nunca** una huella de remitente + fecha (+ asunto): los pares pago + IVA comparten remitente y Date al segundo. Es la causa más plausible del bug viejo.
6. **Solo lectura en el buzón.** El lector usa `EXAMINE` y `BODY.PEEK[]` (el correo crudo completo) y nunca cambia banderas, ni mueve, ni borra.
   - "Procesado" es un estado en la base (`recibido → procesado / error`), no `\Seen`. Las banderas de leído son del dueño.
   - `\Recent` no significa nada en Bridge.
7. **Consulta periódica en REL-001** (por ejemplo, cada 60 s) con el cursor del punto 3. IDLE queda para después, si hace falta; no se probó en SP-001.
8. **La prueba obligatoria del brief §6 en US-012** reproduce la forma real del par: mismo remitente y mismo encabezado Date al segundo, con Message-ID y asunto distintos, y UIDs consecutivos en cualquier orden. Se espera que existan dos registros.

## Alternativas consideradas
| Alternativa | Ventajas | Costos y riesgos |
|---|---|---|
| Certificado como raíz (`add_root_certificate`) | Lo que traen las bibliotecas | Falla con el certificado `CA:TRUE` de Bridge (SP-001, ciclo FAIL 1) |
| Aceptar cualquier certificado | Simple | Cualquier proceso local podría hacerse pasar por Bridge |
| Avanzar con la bandera de leído (`UNSEEN` y marcar `\Seen`) | No necesita cursor | Hipótesis 2 del bug; toca las banderas del dueño |
| Leer INBOX + etiquetas o All Mail | No depende de un filtro de Proton | Mismo correo con varios UID; mezcla correo no bancario |
| Deduplicar por remitente + fecha | No depende del Message-ID | Junta los pares pago + IVA (hipótesis 4) |
| IDLE desde REL-001 | Menos latencia | Sin probar con Bridge; reconexiones; la consulta periódica basta para un solo usuario |
| `imap` (síncrono) | Más usado | ADR-001 pide un cliente asíncrono dentro de Tokio |

## Consecuencias
- US-012 tiene diseño sin repetir el spike: una tabla de correos recibidos con `UNIQUE(message_id)`, una tabla de cursores por buzón, un bloqueo por buzón (brief §6) y el adaptador IMAP.
- El dueño mantiene un filtro de Proton que lleva los correos de los bancos a la carpeta configurada; si cambia la carpeta, se cambia la variable.
- El certificado exportado de Bridge y su archivo de contraseña son parte de la instalación, en Windows y en Linux (pasos en el informe de SP-001).
- Si Bridge regenera su certificado (al reinstalarlo, por ejemplo), hay que volver a exportarlo: el lector falla con un error claro ("certificado de Bridge distinto") y no se conecta.

## Reversibilidad y riesgos
- **El adaptador de buzón** aísla el cliente: cambiar de biblioteca o pasar a IDLE no toca la base.
- **El cursor y el Message-ID** son la parte cara de cambiar: definen las tablas de US-012.
- **Riesgo:** una resincronización de Bridge que cambie el UIDVALIDITY. Lo cubre el punto 3 (releer la carpeta y deduplicar), a costo de una lectura completa.
- **Riesgo:** correos del BCR que no lleguen a Proton. Por definir en US-014.

## Referencias
- SP-001: [especificación](../../specs/SP-001/SP-001.md) e [informe](../spikes/SP-001.md); PR #35, #37.
- Brief §6 (bug de correos simultáneos); ADR-001 (stack); `docs/architecture.md` (adaptador de buzón).
