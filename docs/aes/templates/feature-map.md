# Feature map — [project name]

What the user can do in the product, **as the user calls it** (AES 03 §6). It is the shared vocabulary of the agents and the human: a story, a manual test or a defect report says "the login screen" or "the task filter", and this map says where it lives and what protects it. The orchestrator creates it at inception and updates it at each close, from the item's criteria.

| Feature (the user's words) | Where (screen, route, command) | Delivered by | Regression (tags or checks) | Notes |
|---|---|---|---|---|
| [e.g. Log in with username and password] | [`/login`, `POST /api/sessions`] | [US-002] | [`@US-002`, `specs/US-002/AC-03.verify`] | [e.g. locked for N s after 5 failures] |

## Rules
- One row per thing the user can do, not per component or per endpoint.
- A feature that an item changes keeps its row: update "Where", add the item to "Delivered by", and keep its regression.
- A removed feature is deleted from the map in the same close that removes it.
- QA and the verifier start from here to find what an item touches and what it could break.
