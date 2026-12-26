# Visión de arquitectura — Akashic Finanzas

Solo lo que EN-001 y las primeras historias necesitan (AES 01 §3, §6). El diagrama de componentes es una vista de este texto: su especificación está en `docs/diagrams/architecture.json` y el HTML se genera en `.aes/diagrams/architecture.html` (no versionado).

## Contexto y límites

- **Akashic** son tres servicios independientes (Finanzas, Salud, Notas), cada uno con su repositorio, su contenedor y **su propia base Postgres**. Ninguno depende de otro para funcionar. Cada servicio es solo backend (API, workers y base). Convergen en un único cliente de escritorio, que tiene su propio repositorio con las pantallas de todos (decisión del dueño, 2026-12-25); si un servicio no responde, su módulo muestra "no disponible" y el resto sigue.
- **Este repositorio** es el servicio de Finanzas (API + worker) y, hasta CH-001, también toda la interfaz: shell de escritorio, sistema de diseño y pantallas de Finanzas. CH-001 la mueve al repositorio de la aplicación cuando las pantallas de Finanzas estén terminadas y el backend de Salud esté listo.
- **Actores:** el dueño (único usuario), el cliente de escritorio, el servicio asistente (otro repo, REL-002, solo por MCP).
- **Sistemas externos:** Proton Bridge (IMAP local), BCCR (tipo de cambio). Sin open banking ni scraping con credenciales bancarias.
- **Límite de confianza:** la API no se expone a internet. En REL-001 todo corre en la laptop; en REL-002 el VPS se alcanza solo por Tailscale/WireGuard. Cada consumidor tiene su token.

## Vista de componentes

| Componente | Crate / carpeta | Responsabilidad |
|---|---|---|
| Dominio | `crates/finanzas-domain` | Reglas puras: dinero (`rust_decimal`), quincenas, pendientes, vínculos. Sin E/S ni reloj: reciben datos y devuelven datos |
| Persistencia | `crates/finanzas-store` | Acceso a datos con SQLx; migraciones en `migrations/` con versión de fecha y hora |
| Contrato | `crates/finanzas-contract` | Tipos expuestos de la API (DTO) y su esquema OpenAPI; lo único que comparten servidor y cliente |
| API | `crates/finanzas-api` | Axum + utoipa: valida la entrada en el borde, autentica el token, llama al dominio y a la persistencia |
| Worker de correos | `crates/finanzas-worker` | Lee el buzón por UID + UIDVALIDITY, guarda cada correo crudo, lo procesa por separado (`recibido → procesado / error`), un solo worker por buzón (bloqueo en base) |
| Parsers de correo | `crates/finanzas-parsers` | Un parser por entidad (Wink, BCR), elegido por remitente; puros: correo → datos extraídos |
| Servidor | `crates/finanzas-server` | El binario: arma configuración, API y worker. Es lo que entra en la imagen Docker |
| Sistema de diseño | `crates/akashic-ui` | Tokens (Rosa de té, Velada), fuentes, iconos, ornamentos, Aki y componentes compartidos sobre gpui-kit |
| Shell de escritorio | `crates/akashic-desktop` | Ventana, navegación, preferencias, módulos por servicio |
| Módulo Finanzas | `crates/finanzas-ui` | Pantallas de Finanzas (Inicio, Pendientes, Detalle, Cuentas…); estado separado de las vistas |
| Driver de interfaz | `crates/finanzas-ui-driver` | Monta las vistas reales sin ventana y ejecuta pasos de prueba (`AES_UI_DRIVER`, ADR-001) |
| Aceptación | `tests/acceptance/` | Playwright Test (TypeScript): API por HTTP e interfaz por el driver. Solo QA |

```mermaid
flowchart LR
  owner[Dueño] --> desktop[akashic-desktop + finanzas-ui]
  desktop -- HTTP + token --> api[finanzas-api]
  api --> domain[finanzas-domain]
  api --> store[finanzas-store]
  worker[finanzas-worker] --> parsers[finanzas-parsers]
  worker --> store
  worker -- IMAP UID --> bridge[(Proton Bridge)]
  store --> db[(PostgreSQL)]
  api -- HTTPS --> bccr[(BCCR)]
  assistant[Asistente, REL-002] -. MCP .-> api
```

## Dependencias y reglas

- Dirección permitida: `api`, `worker` → `store`, `parsers` → `domain`. `domain` no depende de nada del proyecto.
- **El cliente (`akashic-ui`, `akashic-desktop`, `finanzas-ui`) nunca depende de crates del servidor**: solo de `finanzas-contract`. Lo comprueba `stack_validate` (lista de dependencias permitidas por crate).
- Las vistas no tienen lógica: el estado y sus transiciones viven en modelos con pruebas unitarias.
- El tiempo es una entrada: el dominio recibe "ahora" como parámetro; el servidor inyecta un reloj.

## Datos

- Dueño de los datos: este servicio, en su base Postgres. Nadie más lee su base.
- Entidades iniciales: entidades financieras (con direcciones remitentes), cuentas (alias, tipo, moneda, **solo últimos 4 dígitos**, buzón), movimientos (monto `NUMERIC`, moneda, tipo de cambio, comercio, categoría, etiquetas, notas, estado activo/anulado), categorías (`ltree`), vínculos entre movimientos, historial de cambios (qué, cuándo, quién: usuario, regla o LLM), correos recibidos (crudo, clave Message-ID/UID, estado), pendientes (`abierto → aclarado | descartado`, datos extraídos en `JSONB`).
- Aclarar un pendiente crea el movimiento y cierra el pendiente **en una sola transacción de base**.
- Ingesta idempotente: reprocesar el mismo correo nunca duplica; dos correos distintos nunca se colapsan.
- Migraciones con versión de fecha y hora (SQLx). La migración de la versión anterior es US-025 (T3).

## Interfaces e integraciones

- API REST JSON con contrato OpenAPI generado (utoipa), publicado en `/api/openapi.json`. Salud en `/api/health`.
- Errores en formato Problem Details (RFC 9457). Montos como cadena decimal con moneda (`{"amount": "8500.00", "currency": "CRC"}`), fechas ISO 8601.
- IMAP contra Proton Bridge detrás de un adaptador de buzón (Gmail/Outlook después). Cómo se lee: ADR-002 (certificado fijado, una carpeta, cursor UIDVALIDITY + UID, deduplicación por Message-ID, solo lectura).
- BCCR: servicio web del tipo de cambio, detrás de un trait (fijable en pruebas).
- MCP (REL-002): rmcp, con permisos por consumidor; sin operaciones de entidades ni cuentas.

## Seguridad y privacidad

- Token por consumidor (cliente de escritorio en REL-001; asistente en REL-002), comparado en tiempo constante; el cliente lo guarda en el llavero del sistema (`keyring`).
- Solo los últimos 4 dígitos de cada cuenta. Al LLM (REL-002) solo comercio y monto.
- Secretos (contraseña de Bridge, tokens, URL de base) por variables de entorno, nunca en el repo.
- Correos crudos son datos personales: viven solo en la base del servicio; el corpus de pruebas se anonimiza antes de entrar al repo.

## Despliegue y operación

- **REL-001: solo local.** `compose.yaml` de desarrollo con el servicio y su Postgres; Docker Desktop en Windows. Proton Bridge corre en la laptop.
- La imagen (`Dockerfile` multi-etapa) existe desde EN-001 y la CI la construye.
- REL-002 (EN-003): VPS por Tailscale, respaldo de base y adjuntos (por ejemplo restic). Más adelante, un repo `akashic-infra` con la definición de despliegue de los tres servicios.
- **Orquestador en el VPS: por definir** entre `docker compose` y **k3s** (Kubernetes ligero), con un ADR en EN-003. Aprender Kubernetes es un objetivo del dueño y cuenta como criterio.
- **Listo para cualquier orquestador** (vale desde EN-001, para que esa decisión salga barata):
  - configuración solo por variables de entorno; nada de configuración dentro de la imagen;
  - `/api/health` (vivo: el proceso responde) y `/api/ready` (listo: hay conexión a la base y las migraciones están aplicadas);
  - apagado limpio al recibir SIGTERM: deja de aceptar peticiones, termina el correo en curso y suelta el bloqueo del buzón;
  - registros a la salida estándar (tracing, formato estructurado);
  - sin estado en el proceso: todo vive en Postgres o en el almacén de adjuntos, de modo que el servicio puede correr en varias réplicas; el bloqueo en base garantiza un solo worker activo por buzón;
  - imagen sin privilegios de root, con la versión en una etiqueta (no `latest`).

## Calidad no funcional

- Escritorio prioritario, referencia 1280 × 800; contraste mínimo 4,5:1; foco y teclado; movimiento reducido; montos sin truncar al 125 % y 150 %.
- Memoria del cliente en el orden del prototipo medido (≈ 80 MB en reposo).
- Ningún correo se pierde en silencio: conteo de control por entidad y aviso de fallos.

## Restricciones y decisiones abiertas

- GPUI y gpui-kit antes de 1.0: versiones fijas, forks propios si hace falta.
- Los recursos del sistema de diseño (fuentes, Aki, ornamentos) están en `context/` (local, fuera de git). La historia que necesita cada recurso lo trae a `crates/akashic-ui/assets/` con su licencia (`Licencias.txt`). Las capturas del prototipo quedan locales como referencia del orquestador.
- Por definir: ver `docs/project-brief.md`.

## ADR relacionados
| ID | Decisión | Estado |
|---|---|---|
| ADR-001 | Stack: Rust + Axum + SQLx + PostgreSQL + GPUI/gpui-kit; aceptación con Playwright + driver GPUI sin ventana; Docker | Aceptado |
