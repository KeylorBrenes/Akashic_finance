# BUG-001 / TASK-001 — El error de la base muestra su causa

- **Criterios:** BUG-001
- **Depende de:** none
- **Nivel de modelo:** standard
- **Presupuesto de producción:** ~5 líneas (dos atributos `#[error]`).
- **Presupuesto de pruebas:** ~35 líneas (una prueba de integración y una unitaria).
- **Datos que ve el rol:** ninguno real; solo la base temporal de Docker de las pruebas.

## Nota de diseño

### Piezas
| Pieza | Nueva o existente | Responsabilidad (una) |
|---|---|---|
| `DbError` en `crates/finanzas-store/src/database.rs` | existente | Describir el fallo de la base con su causa |
| prueba en `crates/finanzas-store/tests/database.rs` | existente (se agrega una función) | Comprobar que la causa de una conexión rechazada aparece y la contraseña no |
| prueba `#[cfg(test)]` en `database.rs` | nueva | Comprobar que el mensaje de migración incluye su causa |

### Patrón (nivel 2)
**Ninguno.** Basta con interpolar la fuente en el mensaje de `thiserror`:
`#[error("Falló la conexión o la consulta: {0}")]` y `#[error("Falló la migración: {0}")]`.

### Lo que no se hace
- No se cambian `health.rs` ni `main.rs`: ya registran `%error`, que tomará la causa del `Display`.
- No se agrega la causa a la respuesta HTTP de `/api/ready`: el Problem Details 503 sigue igual (la causa
  es solo para el registro, nunca para el cliente).
- No se cambia a `#[source]` ni a registrar la cadena de errores con `?error`/`Debug`: el `Debug` de
  `sqlx::Error` puede incluir opciones de conexión.
- No se redacta ni se filtra la URL a mano: `sqlx::Error` no incluye la URL en su `Display`; la prueba lo
  comprueba con una contraseña reconocible.
- No se agregan variantes nuevas a `DbError`.

### Pruebas que la tarea obliga a cambiar
| Prueba | Por qué cambia / por qué no | En la superficie |
|---|---|---|
| `crates/finanzas-store/tests/database.rs::se_recupera_y_admite_consultas_simultaneas` | No cambia: solo comprueba `is_err()`/`unwrap()`, no el texto | sí (se agrega una prueba al archivo) |
| Pruebas de aceptación de EN-001 | No cambian: no leen el texto del registro ni el cuerpo cambia | no |

### Nivel 1 donde no es obvio
- Prueba de integración: `common::TestDb::new()` asegura que Postgres de Docker está arriba (puerto 55432,
  usuario `finanzas`). Construir la URL con contraseña errónea `clave-bug-001` sobre la misma raíz
  (`postgres://finanzas:clave-bug-001@127.0.0.1:55432/postgres`), llamar `Database::new(url).check()` y
  comprobar que `error.to_string()` empieza con `Falló la conexión o la consulta: `, que tiene texto
  después de ese prefijo y que **no** contiene `clave-bug-001`. No se compara el texto exacto de Postgres
  (depende de la versión y del idioma del servidor).
- Prueba unitaria: construir `DbError::Migration(MigrateError::VersionMissing(1))` y comprobar que su
  `Display` empieza con `Falló la migración: ` y contiene el `Display` del `MigrateError`.

### Plan de commits
1. `fix(BUG-001): DbError shows its cause` — los dos atributos y las dos pruebas.

### ¿Cambia el catálogo de diseño?
Sí: "los errores que envuelven otro error incluyen su causa en el `Display` (`{0}`); la causa va al
registro, nunca al cuerpo HTTP".
