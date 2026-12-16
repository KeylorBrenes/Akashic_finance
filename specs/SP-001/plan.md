# Plan técnico — SP-001

Para los agentes. Se borra al cerrar; lo que valga para US-012 pasa al ADR-002.

- **Spike:** [SP-001](SP-001.md)
- **Esbozo estructural:** el prototipo no toca el workspace (`crates/`); vive aparte en `spikes/SP-001/`.

## Contrato de interfaz

| Tipo | Definición |
|---|---|
| CLI | `sp001 probe [--mailbox <M>]...` · `sp001 list --mailbox <M> [--since-uid <N> \| --last <K>]` · `sp001 send-pair --to <dirección> [--tag <texto>]`. Salida: una línea JSON por evento en stdout (detalle en TASK-001). Configuración por variables de entorno `SP001_*`. Código de salida ≠ 0 con un mensaje en stderr si falla la conexión, el TLS o la autenticación |

## Corte vertical
Un binario desechable, fuera del workspace de Cargo y de la CI de `validate.sh` (D-03). Ni migraciones, ni servidor, ni interfaz.

## Tareas

| ID | Resultado | Criterios | Depende de | Presupuesto de producción | Superficie | Agente |
|---|---|---|---|---|---|---|
| TASK-001 | El prototipo `sp001` con probe, list y send-pair | `none` (pruebas técnicas de la nota) | ninguna | 360 | `TASK-001.scope` | programador |

La corrida contra Bridge, el informe y el ADR-002 son del orquestador en el cierre (D-01): el programador no tiene Bridge ni credenciales.

## Riesgos técnicos y preguntas abiertas
- El certificado de Bridge es autofirmado: la nota fija el certificado exportado (D-06). Es `CA:TRUE`: como raíz, webpki lo rechaza; SMTP usa también el verificador fijado, a mano si `lettre` no lo acepta (D-08).
- `UID FETCH n:*` devuelve el último mensaje aunque n sea mayor que el UID más alto (RFC 3501): `list --since-uid` filtra los UID menores que n.
- El prototipo no se compila en la CI (está fuera del workspace): el programador corre sus comandos de validación y el verificador los repite.

## A consolidar al cierre
- ADR: ADR-002 (lector de correos).
- Informe: `docs/spikes/SP-001.md`.
- Borrar `spikes/SP-001/` (D-03).
