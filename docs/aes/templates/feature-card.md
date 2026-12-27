# [The feature, in the user's words: the same as its row in docs/feature-map.md]

- **Code:** `[path/or/pattern/*]`, `[another path]` [what draws it, serves it and stores it: a change there makes this card old]
- **Checked on:** [`aes-features.mjs drive <slug> --mark` writes the commit and the date]

## How to get to it
[From the start of the product: what must exist first (a user, a record), and the steps.]

## Driving it
[One command per line, only of `aes-probe.sh`. Data plainly fake and of this card only: the cards of one run share the database, so no card counts on being the first or on a fixed id: `{id}` is the `id` that an earlier step of the card answered (any field: `{token}`). An interface step must expect something that is there **only because of these steps**: a text that was already on the screen proves nothing. An API step says the status it must answer and a text of its body.]

```sh
bash .claude/scripts/aes-probe.sh ui goto /login fill "Usuario" ana fill "Contraseña" prueba-123 click "Entrar" expect "Tus tareas" shot entrar
bash .claude/scripts/aes-probe.sh --as ana GET /api/tasks   # 200 "title"
bash .claude/scripts/aes-probe.sh --as ana POST /api/tasks --json '{"title":"De la ficha"}'   # 201 "De la ficha"
bash .claude/scripts/aes-probe.sh --as ana DELETE /api/tasks/{id}   # 204
```

## Gotchas
[What made someone lose time here: a wait, a label that repeats, a state that looks like an error. Or "none known".]
