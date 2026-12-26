# ADR-001: Stack de Akashic Finanzas

- **Estado:** Aceptado (dueño, 2026-12-14, EN-001 D-04; probado en EN-001: la plataforma de prueba de GPUI alcanza para el driver sin ventana en Windows y en Linux)
- **Fecha:** 2026-12-14
- **Responsable:** orquestador
- **Aprobador:** dueño del producto

## Contexto

Akashic se rehace como tres servicios independientes (Finanzas, Salud, Notas), cada uno en su contenedor con su propia base, que convergen en un único cliente de escritorio. Finanzas es el primero. El brief (§9) ya trae decisiones del dueño: servidor en Rust, PostgreSQL, cliente nativo GPUI + gpui-kit (prueba de memoria hecha en Windows). En la incepción se decidió además:

- REL-001 corre **solo local** (laptop Windows); el VPS llega en REL-002 (EN-003).
- **Docker Desktop** para Postgres en desarrollo y pruebas, y la **imagen del servicio desde EN-001**.
- El shell de escritorio y el sistema de diseño compartido viven **en este repo por ahora** como crates separadas, y se mueven a `akashic-desktop` cuando empiece Salud (CH-001). **Actualizado por el dueño el 2026-12-25:** se mueve toda la interfaz, también las pantallas de Finanzas, y no al empezar Salud, sino cuando esas pantallas estén terminadas y el backend de Salud esté listo.
- Los roles QA, programador y mecánico corren en Codex (`gpt-6.3-astra`, esfuerzo bajo); el verificador en Claude.

Lo que queda por decidir aquí es **cómo se prueba** (el corredor de aceptación y el driver de interfaz, AES 05 §11), porque las herramientas de AES (RED confirmado, etiquetas por criterio) leen el informe JSON de Playwright.

## Decisión

### Servidor (decidido por el dueño, brief §9)
- **Rust 1.100.1**, fijado con `rust-toolchain.toml`; un **workspace de Cargo**.
- HTTP: **Axum + Tokio**. Contrato **OpenAPI** generado desde el código con **utoipa**.
- Base: **PostgreSQL** con **SQLx** (consultas verificadas al compilar, migraciones con versión de fecha y hora). Dinero en `NUMERIC` y **rust_decimal**; nunca `f64`. `ltree` para categorías, `JSONB` para datos extraídos.
- Worker de correos dentro del servicio (mismo binario o binario hermano del workspace): cliente IMAP asíncrono + **mail-parser**, contra **Proton Bridge**, detrás de un adaptador de buzón.
- MCP (REL-002): **rmcp** con Streamable HTTP. LLM (REL-002): **reqwest** detrás de un trait de proveedor.
- Registros: **tracing**. XML de facturas (REL-002+): **quick-xml**.
- Adjuntos (REL-002): en disco, direccionados por SHA-256, detrás de un puerto.

### Cliente (decidido por el dueño, brief §9)
- **GPUI + gpui-kit** a versión fija; si un componente necesita cambios, fork propio referenciado por git con commit fijo (nunca editar `~/.cargo`).
- Habla con la API **solo por HTTP**, con un cliente Rust generado del OpenAPI o una crate de contrato compartida (`finanzas-contract`); token en el llavero del sistema (`keyring`).

### Empaquetado
- `Dockerfile` multi-etapa del servicio (API + worker) y `compose.yaml` de desarrollo con el servicio y **su propio Postgres**. La CI construye la imagen.

### Pruebas (por decidir aquí; recomendación)
- **Unitarias y de integración:** `cargo test` (con `proptest` para propiedades; base temporal por prueba).
- **Aceptación de la API:** **Playwright Test** (TypeScript) en `tests/acceptance/`, con su `request` contra el binario ya construido, etiquetas `@US-NNN` / `@US-NNN-AC-NN`. Así funcionan tal cual las herramientas de AES (RED confirmado, trazabilidad, `--grep`).
- **Aceptación de la interfaz — driver (AES_UI_DRIVER):** un binario Rust del workspace (`finanzas-ui-driver`) que monta las **vistas reales** del cliente sobre la plataforma de prueba de GPUI (sin ventana), contra la API real, y ejecuta los pasos de `aes-probe.sh ui` (`goto`, `fill`, `click`, `expect`, `shot`) por identificador de elemento. Las pruebas de Playwright lo invocan como proceso. Corre igual en Windows y en la CI de Linux sin pantalla. EN-001 lo prueba con un flujo.
- **Prueba manual agéntica en Windows:** computer use de Claude Code sobre la app compilada (capa 2 del brief), con capturas en el informe del verificador. En Linux no hace falta: desde CH-020 el paso `shot` del driver guarda una imagen de la ventana, dibujada sin pantalla (con GPU, o por software en la CI).

## Alternativas consideradas

| Alternativa | Ventajas | Costes/riesgos |
|---|---|---|
| **Aceptación de API en Playwright + driver GPUI sin ventana (recomendada)** | Las herramientas de AES funcionan sin cambios; una sola forma de etiquetar y filtrar; el driver prueba las vistas reales en la CI de Linux sin pantalla | Dos lenguajes en el repo (Rust + TypeScript solo para pruebas); hay que construir el driver en EN-001 sobre una API de prueba de GPUI poco documentada |
| Aceptación toda en Rust (`cargo test` con nombres por criterio) | Un solo lenguaje | AES espera el informe JSON de Playwright: habría que adaptar RED confirmado, trazabilidad y comandos de CI (desviación del estándar que mantener en cada actualización) |
| Driver por accesibilidad de la plataforma (UI Automation / AT-SPI) | Prueba la app real empaquetada, como la ve un lector de pantalla | GPUI no garantiza exponer un árbol de accesibilidad completo antes de 1.0; en Linux sin pantalla necesita compositor headless + AT-SPI: frágil y lento para cada criterio. Se reserva para la verificación en Fedora (brief §13.6) |
| Postgres nativo en Windows en vez de Docker | Sin Docker Desktop | Distinto a la CI y al VPS; no hay base desechable por corrida. Descartado por el dueño |

## Consecuencias

- `ci/stack.sh` declara los ecosistemas `cargo` y `npm` (solo `tests/acceptance`) y los lenguajes `rust` y `typescript`; auditoría con `cargo audit` y `npm audit`.
- Máquina local: Rust 1.100.1 (ya instalado), **Docker Desktop**, Node LTS y los navegadores de Playwright no hacen falta (solo `request` y el driver), Semgrep vía `aes-doctor`.
- Las crates del cliente nunca dependen de las del servidor (regla de lint: solo `finanzas-contract`), para facilitar CH-001 (el shell, hoy en `finanzas-ui`, hay que separarlo antes de mover).
- La CI de Linux compila GPUI: necesita las dependencias de sistema de GPUI (xcb, xkbcommon, wayland, fontconfig, vulkan headers) en la acción de stack.

## Reversibilidad y riesgos

- Rust, Postgres y GPUI: costosos de revertir; decididos por el dueño con evidencia (prueba de memoria).
- GPUI/gpui-kit antes de 1.0 (brief §13.6): versiones fijas y forks propios. Si la plataforma de prueba de GPUI no alcanza para el driver, EN-001 lo reporta BLOCKED y se vuelve a esta decisión (alternativa: accesibilidad de la plataforma).
- Playwright solo como corredor: cambiarlo es reescribir `tests/acceptance`, no el producto.

## Referencias

- `context/akashic-finanzas-brief.md` §3, §9, §13 (local, fuera de git).
- `docs/architecture.md`, `docs/project-profile.md`, EN-001.
