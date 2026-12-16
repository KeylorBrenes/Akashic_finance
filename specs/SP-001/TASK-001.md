# TASK-001 — El prototipo `sp001`: probe, list y send-pair contra Proton Bridge

- **Spike:** SP-001
- **Track:** T2
- **Estado:** Ready
- **Agente:** programador
- **Nivel de modelo:** standard
- **Datos que ve el rol:** solo código (nunca Bridge, credenciales ni correos)
- **Depende de:** ninguna
- **Riesgo:** Medio
- **Ciclos FAIL acumulados:** 0 / 3

## Objetivo y resultado esperado
Un binario de línea de comandos, desechable, que el orquestador corre contra el Proton Bridge del dueño para responder las preguntas P-01 a P-05 de `specs/SP-001/SP-001.md`. Imprime **solo metadatos**: nunca el cuerpo de un correo, ni el asunto, ni el Message-ID en claro, ni direcciones completas.

## Alcance
Un paquete de Cargo propio en `spikes/SP-001/` (con su `Cargo.toml`, su `Cargo.lock` y una tabla `[workspace]` vacía para que Cargo no lo asocie al workspace de la raíz), con un binario `sp001` y sus pruebas unitarias en línea (`#[cfg(test)]`).

## Fuera de alcance
- Nada en `crates/`, `Cargo.toml` ni `Cargo.lock` de la raíz: el prototipo no entra al workspace ni a `ci/stack.sh`.
- Cambiar banderas, mover, borrar o copiar correos (ni `STORE`, ni `COPY`, ni `MOVE`, ni `EXPUNGE`, ni `SELECT`: solo `EXAMINE`).
- Leer cuerpos o adjuntos; parsear montos; guardar nada en disco.
- IDLE, reintentos, bloqueo por buzón, base de datos: son de US-012.
- Pruebas de integración contra un servidor IMAP real o simulado: el prototipo se prueba contra Bridge en la corrida del orquestador.

## Criterios que pone en verde
`none`: las pruebas técnicas de esta nota.

## Contexto técnico
- ADR-001: Tokio; cliente IMAP asíncrono; rustls (el workspace ya usa `tls-rustls`).
- Proton Bridge escucha en `127.0.0.1:1143` (IMAP, STARTTLS) y `127.0.0.1:1025` (SMTP, STARTTLS), con un certificado autofirmado que el dueño exporta desde Bridge (Ajustes → Exportar certificados TLS) como PEM.
- Identificadores y comentarios en inglés.

## Superficie de cambio
`specs/SP-001/TASK-001.scope`:
```
spikes/SP-001/**
```

## Restricciones y permisos
- **Dependencias autorizadas** (solo en `spikes/SP-001/Cargo.toml`): `tokio` (rt-multi-thread, macros, net), `async-imap` (runtime-tokio, sin TLS propio), `tokio-rustls`, `rustls` (con el proveedor `ring` o `aws-lc-rs`), `rustls-pki-types` (lectura de PEM), `lettre` (tokio1, rustls, smtp-transport, builder; sin native-tls), `futures`, `sha2`, `hex`, `serde` + `serde_json`, `chrono`, `clap` (derive), `anyhow`. Como dependencias de desarrollo: `rcgen` y `proptest = "1"` (la herramienta de propiedades de ADR-001; el paquete está fuera del workspace y la declara él mismo). Pruebas de propiedades donde aplican: `filter_since` nunca devuelve un UID menor que n, y `same_second_groups` solo agrupa registros del mismo dominio y segundo. El `FAIL [dependencies]` del guardia por estas es esperado; el resto se comprueba con `AES_ALLOW_DEPS=1`.
- La contraseña se lee de un **archivo** (`SP001_PASS_FILE`), nunca de un argumento ni de una variable con la clave; no se imprime ni en errores.

## Nota de diseño

### Configuración (variables de entorno)
| Variable | Obligatoria | Valor por defecto | Uso |
|---|---|---|---|
| `SP001_USER` | sí | — | Usuario IMAP/SMTP de Bridge (y remitente de send-pair) |
| `SP001_PASS_FILE` | sí | — | Ruta de un archivo con la contraseña de Bridge (se recortan espacios y saltos de línea finales) |
| `SP001_CERT` | sí | — | Ruta del certificado de Bridge en PEM (el primero del archivo) |
| `SP001_IMAP` | no | `127.0.0.1:1143` | Host:puerto IMAP |
| `SP001_SMTP` | no | `127.0.0.1:1025` | Host:puerto SMTP |

Si falta una obligatoria: salida 2 y en stderr `falta la variable SP001_…`.

### Piezas
1. **`tls` — certificado fijado (D-06), ~45 líneas.** Un `rustls::client::danger::ServerCertVerifier` que acepta el servidor **solo** si el certificado final es byte a byte el DER leído de `SP001_CERT` (ignora nombre y fecha); las firmas del handshake se validan con `verify_tls12_signature`/`verify_tls13_signature` del proveedor criptográfico. Una función `client_config(cert_der) -> rustls::ClientConfig`.
2. **`imap` — conexión, ~60 líneas.** TCP a `SP001_IMAP`; `async_imap::Client::new`; leer el saludo; `STARTTLS` (`run_command_and_check_ok`); envolver el stream con `tokio_rustls::TlsConnector` (nombre `127.0.0.1` o el host de la variable); `Client::new` sobre el stream TLS; `login`. El error de login muestra el texto del servidor, nunca la contraseña. Si async-imap no permite STARTTLS así, se puede hacer el saludo y el `STARTTLS` a mano sobre el TCP antes de crear el cliente; anotar cuál se usó.
3. **`probe`, ~35 líneas.** `CAPABILITY` → `{"event":"capabilities","caps":[…]}`. `LIST "" "*"` → `{"event":"mailboxes","names":[…]}`. Para cada `--mailbox` (por defecto `INBOX`): `EXAMINE` → `{"event":"mailbox","name","uidvalidity","uidnext","exists","highestmodseq"}` (`null` si no viene). Además `{"event":"connected","at":"<RFC 3339 local>"}` al inicio, para comparar corridas.
4. **`list`, ~60 líneas.** `EXAMINE <M>`. Rango de UID: `--since-uid N` → `UID FETCH N:*` y se **descartan** los UID < N (RFC 3501: `N:*` siempre trae el último); `--last K` → `UID SEARCH ALL`, los K mayores; sin ninguna → todos. Fetch: `(UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER.FIELDS (DATE FROM MESSAGE-ID SUBJECT)])`. Una línea por correo:
   `{"uid":123,"internaldate":"2026-12-15T21:28:05-06:00","date_header":"<texto del encabezado Date>","from_domain":"bncr.fi.cr","message_id_sha256":"<16 hex>","subject_sha256":"<16 hex>","subject_len":42,"size":5120,"flags":["\\Seen"]}`
   `from_domain`: solo la parte después de `@` de la primera dirección del From, en minúsculas. Las huellas: los primeros 16 hex del SHA-256 del valor del encabezado sin espacios a los lados (`null` si falta). Al final, `{"event":"summary","mailbox","uidvalidity","count","same_second":[[uid,uid,…],…]}`: grupos de 2 o más correos con el **mismo `from_domain` y el mismo INTERNALDATE al segundo**.
5. **`send-pair`, ~45 líneas.** Dos mensajes de `SP001_USER` a `--to`, con el **mismo** encabezado `Date` (el segundo actual), asuntos `SP-001 <tag> cargo` y `SP-001 <tag> IVA` (`tag` por defecto: la hora `HHMMSS`), cuerpo de texto fijo `Prueba de SP-001.`. Se envían a la vez, cada uno por su propia conexión SMTP (`tokio::join!`), con STARTTLS y **el verificador fijado de la pieza 1** (D-08: el certificado de Bridge es autofirmado con `CA:TRUE`, y como raíz con `add_root_certificate` webpki lo rechaza como `CaUsedAsEndEntity`; esa alternativa queda prohibida) y autenticación con usuario y contraseña. Si lettre no acepta una `rustls::ClientConfig` propia, el intercambio SMTP se hace a mano sobre tokio + tokio-rustls (EHLO, STARTTLS, EHLO, AUTH PLAIN, MAIL FROM, RCPT TO, DATA, QUIT, comprobando cada código de respuesta), ~60 líneas, y lettre sale de `Cargo.toml` (lo que `imap.rs` usaba de él, también). Los errores de SMTP y de `UID FETCH` conservan su causa (error de la biblioteca o respuesta del servidor), nunca la contraseña ni la línea AUTH/LOGIN. Por cada uno: `{"event":"sent","subject","message_id","date","at":"<RFC 3339 con milisegundos>"}`. Aquí sí se imprimen asunto y Message-ID: son los correos de prueba.
6. **`main` / CLI, ~15 líneas.** clap con los tres subcomandos; `anyhow` para errores; salida 1 con el error en stderr.

### Funciones puras con prueba
- `redact_from_domain(&str) -> Option<String>` (con nombre visible, con `<…>`, sin `@`).
- `fingerprint(Option<&str>) -> Option<String>`.
- `same_second_groups(&[Record]) -> Vec<Vec<u32>>`.
- `filter_since(uids, n)` (el caso de `N:*`).
- El verificador fijado: acepta el certificado idéntico y rechaza otro (generados con `rcgen`).
- `Record` serializado no tiene más campos que los de la pieza 4 (la prueba compara las claves del JSON).

## Comandos de validación exactos
```
cargo fmt --manifest-path spikes/SP-001/Cargo.toml --check
cargo clippy --manifest-path spikes/SP-001/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path spikes/SP-001/Cargo.toml --locked
cargo run --manifest-path spikes/SP-001/Cargo.toml --locked -- --help
```
(y `bash ci/validate.sh` sigue en verde: el workspace no cambia).

## Pruebas de regresión afectadas

| Archivo de prueba | ¿Cambia? | Por qué |
|---|---|---|
| todas las de `crates/` y `tests/acceptance/` | No | El prototipo está fuera del workspace |

## Presupuesto
- **Presupuesto de producción:** 360
- **Presupuesto de pruebas:** 180

(Enmienda del ciclo FAIL 1: la entrega inicial tiene 316 líneas; D-08 agrega el SMTP a mano y la causa de los errores, y quita el uso de lettre.)

## Plan de commits
1. `feat(SP-001): prototype skeleton, configuration and pinned TLS` — pieza 1, 6 y la configuración + sus pruebas
2. `feat(SP-001): IMAP probe and list` — piezas 2 a 4 + sus pruebas
3. `feat(SP-001): send-pair over SMTP` — pieza 5

## Condición de terminado
Los comandos de validación en verde (salida capturada), `--help` de los tres subcomandos, y el informe con la elección de STARTTLS en IMAP y de cómo se hizo el SMTP (lettre con la config fijada o a mano).
