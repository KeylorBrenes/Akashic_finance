# Perfil del proyecto — Akashic Finanzas

- **Versión de AES:** 2.23.2
- **Idioma del proyecto (`AES_LANG`):** es
- **Dueño del producto / aprobador humano:** el dueño (GitHub `GG_WellCoded`)
- **Repositorio:** el de este checkout (`origin`)
- **Ramas (07 §7):** `main` (publicado) y `dev` (integrado), ambas protegidas; ramas cortas desde `dev`, hotfixes desde `main`
- **Release:** lo aprueba el dueño; etiqueta `vX.Y.Z` en `main`; notas en `docs/releases/`
- **Copia local del DoR/DoD:** `docs/aes/08-definition-of-ready-and-done.md`

## Roles: harness y modelo
| Rol | Harness | Modelo | Invocación | Identidad con la que publica | Proveedor y términos de datos (06 §12) |
|---|---|---|---|---|---|
| Orquestador | Claude Code | Claude Opus 5.6 | sesión principal | app de los agentes | Anthropic |
| QA | Claude Code (subagente) | Claude Sonnet 5.6 | subagente `qa` | el orquestador publica | Anthropic |
| Pruebas adversariales (tres pasadas antes del RED) | Claude Code, sesión sin herramientas | Claude Sonnet 5.6, esfuerzo medium | `claude -p`, una sesión nueva por pasada | van en el plan de pruebas de QA | Anthropic |
| Programador | Claude Code (subagente) | Claude Sonnet 5.6 | subagente `programmer` | el orquestador publica | Anthropic |
| Mecánico | Claude Code (subagente) | Claude Sonnet 5.6 | subagente `mechanic` | el orquestador publica | Anthropic |
| Verificador | Claude Code (subagente) | Claude Sonnet 5.6 | subagente `verifier` | app de los agentes | Anthropic |
| Auditor | Claude Code (subagente) | Claude Sonnet 5.6 | subagente `auditor` | app de los agentes | Anthropic |
| Segunda revisión | OpenCode, en la máquina local | `deepseek/deepseek-flash` | `.claude/scripts/aes-ocr.sh review` (la corre el verificador) | va en el informe del verificador | DeepSeek |

Vinculación en `.claude/aes.env` (`AES_BIND_*`). El orquestador, en Opus, elige el modelo de cada subagente según `aes-bind.sh`. La segunda revisión (DeepSeek) es la única de otra familia que el programador.

### Niveles de modelo por tarea (06 §12.1)
| Nivel | Cuándo se usa | Programador | Verificador | Proveedor |
|---|---|---|---|---|
| estándar | Por defecto | `claude:sonnet` | `claude:sonnet` | Anthropic |
| alto | Tarea difícil: contexto muy grande, razonamiento entre muchas piezas, dos ciclos FAIL por defectos de código | `claude:sonnet` | `claude:sonnet` | Anthropic |

Los dos niveles usan hoy el mismo modelo, por decisión del dueño (CH-021). Una tarea puede pedir otro con `**Nivel de modelo:** claude:opus`, y el dueño lo aprueba en el PR de la historia.

**Brecha de familias (06 §12), aceptada por el dueño en CH-021 (2026-12-24):** el programador, QA y el verificador son el mismo modelo, así que un error propio de ese modelo puede pasar las tres veces. La compensan la segunda revisión, de DeepSeek, las pruebas en la CI y la demo del dueño. Se revisa cuando vuelva a haber cuota de ChatGPT.

Si un rol vuelve a Codex (06 §12, punto 3): los hooks de AES corren por `.codex/hooks.json` → `codex-guard.sh`; `aes-codex.sh` comprueba después que corrieron y, si no, trata la ejecución como compuerta fallida.

## Producto y contexto
- Objetivo: registro financiero al día con poco esfuerzo; cifras confiables calculadas por código (ver `docs/project-brief.md`).
- Usuarios: el dueño, único usuario.
- Restricciones: principios del brief §4; Costa Rica (CRC/USD, sin open banking); sin LLM en REL-001.
- Entornos: REL-001 solo local (Windows + Docker Desktop); CI en GitHub Actions (Ubuntu); VPS por Tailscale desde REL-002.

## Stack
- Lenguaje y versión: Rust 1.100.1 (`rust-toolchain.toml`); TypeScript solo en `tests/acceptance`.
- Framework: Axum + Tokio, utoipa, SQLx; GPUI + gpui-kit (versión fija); rmcp en REL-002.
- Base de datos: PostgreSQL (contenedor propio del servicio).
- Infraestructura/despliegue: imagen Docker multi-etapa + `compose.yaml` de desarrollo. La CI baja las imágenes base de copias privadas en `ghcr.io`, que el workflow `ci-images` actualiza cada semana (CH-019).
- Integraciones: Proton Bridge (IMAP), BCCR (tipo de cambio).

## Arquitectura y convenciones
- Directorios/módulos: `crates/` (ver `docs/architecture.md`), `migrations/`, `tests/acceptance/`.
- Patrones: dominio puro; validación en el borde; el cliente solo por HTTP con `finanzas-contract`.
- Contratos y APIs: OpenAPI generado (`/api/openapi.json`); Problem Details.
- ADRs: `docs/adr/`.
- Compatibilidad: migraciones solo hacia adelante con versión de fecha y hora.

## Backlog
- Herramienta / ubicación: `docs/backlog.md` (02 §11); tablero `.aes/board.html`
- Releases: REL-001 (en curso), REL-002, REL-003
- Prefijos: `US-`, `EN-`, `BUG-`, `CH-`, `ST-`, `SP-`
- Prioridad: P0 (bloquea el release) · P1 · P2 · P3
- Puntos: Fibonacci 1, 2, 3, 5, 8, 13 (8 o más se parte)
- Estados: Draft, Ready, In Progress, In Review, Ready for Acceptance, Done, Blocked
- Criterios propios de T0–T3: los de 02 §8; todo lo que toca datos existentes (US-025) o el token/permisos es T3.

## Skills y herramientas (06 §6.2)
| Skill / herramienta | Tipo | Origen y versión | Licencia | Revisada por | Roles |
|---|---|---|---|---|---|
| aes-debugging | Técnica | AES 2.15.0 | MIT | dueño | Programador, mecánico |
| aes-inception | Técnica | AES 2.15.0 | MIT | dueño | Orquestador |
| impeccable | Técnica + herramienta | 4.13.14 (`docs/aes/skills.lock`), a nivel de usuario | Apache-2.0 | dueño | Orquestador, programador y verificador (su detector solo revisa archivos web: en GPUI no reporta nada). La CI no la tiene |
| archify | Herramienta | 3.3.5 (`docs/aes/skills.lock`), a nivel de usuario | MIT | dueño | Orquestador: genera `.aes/diagrams/*.html` desde `docs/diagrams/*.json` |
| Open Code Review | Herramienta | 1.14.4 (`AES_OCR_VERSION`) | Apache-2.0 | dueño | Programador, verificador, CI |

- **Dónde viven las skills de terceros:** nunca en el repo. Se instalan a nivel de usuario: `~/.claude/skills/<nombre>/` (orquestador y verificador) y `~/.agents/skills/<nombre>/` (QA, programador y mecánico en Codex), con la versión y su suma en `docs/aes/skills.lock` y los roles en esta tabla (AES 2.16.0). Así las ven todos los worktrees sin contaminar el repo. En otra máquina: `bash .claude/scripts/aes-skills.sh sync` (o `install <carpeta>`); `aes-skills.sh check` (lo corre `aes-doctor`) comprueba la versión.
- Análisis estático de seguridad en CI (05 §7): Semgrep 1.187.0 (`aes-semgrep.sh`), reglas fijas del proyecto; bloquea severidad ERROR.
- Detector de interfaz en CI: no aplica (impeccable es local y no entiende GPUI); la fidelidad visual la revisa el verificador contra `docs/design/` y las capturas.
- Llamadas de red que una skill no permite apagar: ninguna en uso.

## Adaptador de stack (05 §14)
- Ecosistemas: `cargo` (auditoría `cargo audit --file <Cargo.lock>`), `npm` (solo `tests/acceptance`, `npm audit`).
- Lenguajes: `rust` (fmt, clippy `-D warnings`, `cargo test`, ancho de comentarios 100), `typescript` (`prettier --check`, `tsc --noEmit`) y `sql` (las pruebas de integración de Rust aplican las migraciones SQLx a PostgreSQL real).
- Herramientas: `cargo cargo-audit node npm`, instaladas en `.github/actions/aes-stack` (más las bibliotecas de sistema de GPUI).
- Revisión por commit (`stack_quick`): formato, ancho de comentarios, tipos de `tests/acceptance` y Clippy de todo el workspace, con sus pruebas (CH-018). De 1 a 26 s con lo demás compilado; 92 s la primera vez en un worktree nuevo.
- Exenciones (`ci/stack.exempt`): ninguna.
- Recetas de `aes-stack`: cargo, npm y SQL con aplicación de migraciones en las pruebas del servidor.
- Pruebas basadas en propiedades: `proptest`.
- Reglas de nivel 1 en linter (EN-001): `clippy.toml` con `disallowed-types` (`f32`/`f64` en crates de dinero, con razón) y `disallowed-methods` (`SystemTime::now`/`Utc::now` en `finanzas-domain`); `#![deny(clippy::unwrap_used)]` fuera de pruebas; una comprobación en `stack_validate` de que las crates del cliente solo dependen de `finanzas-contract` entre las del proyecto.

## Revisión de código (05 §7.1)
- Andamiaje: Open Code Review en modo delegación.
- Reglas del proyecto: `.opencodereview/rule.json`.
- Segunda revisión: local, con OpenCode y DeepSeek (`aes-ocr.sh review`), a cargo del verificador; en la CI está apagada (`AES_OCR_REVIEW=0`).
- CI local: el hook `pre-push` corre el job `checks` en un contenedor (`aes-preflight.py`, con `act`) antes de cada push; no reemplaza la CI remota.
- Qué bloquea: un hallazgo crítico nuevo; el resto lo confirma el verificador.

## Diseño (10)
- Catálogo de diseño: `docs/design-catalog.md` (lo crea EN-001).
- Contorno estructural: `cargo doc` / firmas públicas por crate.
- Reglas de nivel 1 en linter: ver "Adaptador de stack".
- Mapa de funcionalidades: `docs/feature-map.md`.
- Sistema visual: `DESIGN.md` y `docs/design/` (aprobados; cambiarlos es decisión del dueño).

## Defectos y compuerta de estabilización (02 §9)
- Severidad: Crítico / Alto / Medio / Menor.
- Límite de defectos Menores abiertos: 5.
- Compuerta: `ci/defect-gate.sh` en CI.
- Hallazgos tras un PASS: lo que agrega la tarea se corrige antes de integrar; el resto va al backlog con severidad.
- Ejecuciones sin fallo para considerar estable una prueba corregida: 20.

## Autonomía ganada (00 §8)
- Merge automático de T0: apagado.
- Umbral: 20 (`AES_AUTOMERGE_T0_MIN`).

## Calidad y pruebas
- Unitarias: `cargo test -p <crate>`.
- Integración: `cargo test --workspace` (Postgres de Docker; base temporal por prueba).
- Aceptación: `bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@US-001(?![\w-])"`.
- Lint / formato: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
- Tipos: el compilador; `tsc --noEmit` en aceptación.
- Seguridad / dependencias: Semgrep, `bash ci/audit.sh`.
- Auditoría de dependencias: `ci/audit.sh`, nivel `high`, semanal (`aes-audit.yml`).
- Modelo del orquestador por track: T2/T3 en el más capaz; T0/T1 pueden empezar en el estándar.
- Presupuesto de producción por tarea: 300 líneas (sin pruebas); tolerancia de CI 25 %.
- Presupuesto de pruebas: estimado; límite de revisión del PR 800 líneas; pruebas en línea de Rust `#[cfg(test)]` (por defecto).
- Migraciones: SQLx con versión de fecha y hora (`sqlx migrate add`), nunca el número siguiente a mano.
- Experimentos en paralelo: apagados.
- Aprobación humana de tareas verificadas: merge del PR con el informe del verificador publicado.
- Prueba manual agéntica: API con `aes-probe.sh`; interfaz con `aes-probe.sh ui` por `AES_UI_DRIVER`. Su paso `shot` guarda una imagen de la ventana (1280 × 800, el tamaño de las capturas aprobadas), sin abrir nada en el escritorio: el verificador la abre y la compara con la pantalla aprobada (CH-020). Para que el cliente se conecte, el driver necesita `FINANZAS_API_URL` y `FINANZAS_UI_TOKEN_FILE`. En Windows no hay imagen: computer use de Claude Code con capturas.
- Servidores: `aes-servers.sh` / `aes-lock.sh`; puerto por defecto 5080 (`AES_PORT_5080`); cada arranque crea su propia base vacía y la borra al detenerse (`ci/manual-server.mjs`, CH-008).
- RED: `ci/red-check.mjs` sobre el informe JSON de Playwright.
- Comandos de verificación por ítem: `specs/<ID>/*.verify`.
- Entorno: `bash .claude/scripts/aes-doctor.sh` (Rust con compilación mínima, Node, Docker, Codex, Semgrep, OCR).

## Feedback speed — velocidad de retroalimentación (05 §13)
- Presupuesto: prueba enfocada < 30 s · suite de aceptación de un ítem < 2 min · CI de una tarea < 5 min (la primera compilación de GPUI en frío lo excede: la caché de `Swatinem/rust-cache` es obligatoria; EN-001 registra la línea base).
- Reglas (checklist `aes-harness`):
  1. Medir antes de adivinar: el cierre de EN-001 registra los tiempos por paso como línea base.
  2. Compilar una vez y cachear por `Cargo.lock`: `Swatinem/rust-cache@v2`; `cargo build --workspace --locked` una vez y los pasos siguientes reutilizan `target/`.
  3. El fixture de aceptación arranca el binario ya construido (`target/debug/finanzas-server`, `finanzas-ui-driver`), nunca `cargo run`.
  4. Aceptación en paralelo desde la primera prueba: cada worker de Playwright con su servidor en `AES_PORT_5080` + índice del worker y **su propia base** Postgres (nombre único por worker); ningún puerto literal.
  5. Herramientas cacheadas: cargo-audit vía `install-action`, Semgrep en `.aes/tools`; sin navegadores de Playwright (solo `request` y el driver).
  6. Un `.verify` pesado corre solo su módulo, y uno que repite pruebas repite solo las que lo necesitan (CH-023: `BUG-009.verify` pasó de 71–132 s a 19 s en la CI).
  7. Toda regla verificable va al linter (`stack_validate`): fmt, clippy, ancho de comentarios 100, dependencias del cliente, tipos prohibidos.
  8. Configuración de formato versionada: `rustfmt.toml` (ancho 100), `.editorconfig`, `tsconfig` de aceptación (EN-001).
  9. Herramientas para cada vinculación: `aes-doctor` cubre Rust, Node, Docker, Codex, Semgrep, OCR; Codex corre sin sandbox (`AES_CODEX_SANDBOX=danger-full-access`, CH-005): `workspace-write` denegó la caché de npm; el control que queda son los hooks de AES, comprobados por `aes-codex.sh`.
  10. El tiempo es una entrada: el dominio recibe "ahora"; el servidor acepta un reloj fijo en pruebas (variable de entorno de prueba) — cada nota de diseño dice cómo.
  11. Aislamiento de datos: cada prueba crea sus datos con un marcador propio; ningún conteo global ni de migraciones.
  12. Ayudantes compartidos desde la primera prueba: `tests/acceptance/support/` (cliente de API con token, creación de entidades/cuentas, driver de interfaz) y `crates/*/tests/common/`.
  13. Espera corta en RED: `playwright.config` lee `AES_EXPECT_TIMEOUT` (3000 ms en RED).
  14. Archivos compartidos partidos por pantalla o módulo desde el inicio: una vista por archivo en `finanzas-ui`, textos por pantalla, rutas de la API por recurso.
  15. Migraciones con versión de fecha y hora.
  16. Directorio de compilación: **compartido** (`CARGO_TARGET_DIR` común a los worktrees), porque GPUI compila lento; los roles se turnan con el candado de servidores. Si aparece contención, se pasa a uno por rol.
  17. Flujo configurado: `aes-flow-setup.sh` y `aes-doctor.sh` antes del primer PR de EN-001.
  18. Esta sección existe antes del primer ítem.
- Política de auditoría de dependencias: `cargo audit` y `npm audit --audit-level=high` en cada PR que cambia dependencias y cada semana.

## Controles por capas (06 §9)
Los de la instalación de AES 2.15.0 sin cambios (hooks de `.claude/hooks/`, `codex-guard.sh` para Codex, guard y compuertas en CI).

## Permisos de los agentes y operación
- El programador edita: la superficie de su tarea (`specs/<ID>/<TASK>.scope`) dentro de `crates/`, `migrations/`, `Cargo.*`, `Dockerfile`, `compose.yaml`.
- Rutas protegidas: las de `CLAUDE.md`.
- Pruebas holdout: según AES (`tests/acceptance/` con las de holdout fuera del alcance del programador).
- Operaciones con aprobación: dependencias nuevas, migraciones, cambios de token/permisos, migración de datos.
- MCP/CLI expuestos: ninguno en REL-001.
- Secretos: variables de entorno locales (`.env` fuera de git) y secretos de GitHub; token del cliente en el llavero.
- Ramas/worktrees: `aes-wt.sh`, un worktree por rol.
- Corte por fallos: 3.
- Notas del orquestador: `.aes/` (no versionado).

## Riesgo y release
- Clasificación: 02 §8.
- Controles T3: migración de datos (US-025) con respaldo previo y ensayo sobre copia; autenticación (US-001).
- Migraciones/rollback: hacia adelante; respaldo de la base antes de cada release.
- Aprobación de despliegue: el dueño.

## Mejora del harness
- Registro de fallos: `docs/agent-failure-log.md`
- Hallazgos y métricas: `docs/harness-findings.md`
- Retrospectiva compuesta: al cierre de cada release.

## Excepciones a AES
| Regla | Razón | Riesgo | Mitigación | Aprobador | Revisión/vencimiento |
|---|---|---|---|---|---|
