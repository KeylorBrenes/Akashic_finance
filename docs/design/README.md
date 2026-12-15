# Sistema de diseño de Akashic (referencia versionada)

Copia de las partes de texto del paquete de diseño aprobado (`context/akashic-design-system/`, local y fuera de git). La dirección visual ya está decidida: **no se vuelve a discutir sin el dueño** (CLAUDE.md). Los archivos se copian tal cual; sus rutas relativas apuntan al paquete original.

| Aquí | Original en `context/` | Para qué |
|---|---|---|
| `../../DESIGN.md` | `akashic-design-system/DESIGN.md` | Dirección visual |
| `encargo-implementacion.md` | `akashic-design-system/AGENTS.md` | Precedencia de fuentes y criterios de entrega |
| `GUIA-GPUI.md` | `akashic-design-system/GUIA-GPUI.md` | Traslado a Rust + GPUI, breakpoints, fidelidad |
| `componentes/*.md` | `akashic-design-system/componentes/` | Especificación de cada componente |
| `pantallas/*.md` | `akashic-design-system/pantallas/specs/` | Especificación de cada vista |
| `tokens/*.json` | `akashic-design-system/tokens/` | Valores de color, tipografía y medidas (rigen sobre el resto) |
| `aki-catalogo-estados.md`, `aki-*.json` | `aki-catalogo-estados.md`, `mascota/` | Expresiones de Aki y su uso por vista |

**Lo que no está en git** (pesa ~100 MB): el prototipo `Akashic.html`, las 58 capturas de `pantallas/capturas`, las fuentes, las ilustraciones y los PNG de Aki. Cada historia que necesita un recurso lo copia a `crates/akashic-ui/assets/` junto con su licencia (`Licencias.txt`: fuentes OFL). Las capturas que sirvan de referencia a un ítem se adjuntan en su `specs/<ID>/` cuando llega su turno.

**Precedencia** (del encargo): el brief rige funcionalidad y datos; prototipo y capturas rigen composición y estados visibles; los tokens rigen valores y medidas.
