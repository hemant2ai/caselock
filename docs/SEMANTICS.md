# `caselock` Transition Semantics & Concurrency Model

## 1. State Machine (`mode` & `allowed_actions`)

Every `AppState` snapshot includes `version: 1`, monotonically increasing `seq`, `mode`, `items`, `last_action`, and `allowed_actions`:

| Current `mode` | `allowed_actions` |
|---|---|
| `draft` | `add_item`, `toggle_item`, `set_mode`, `reset` |
| `review` | `toggle_item`, `set_mode`, `reset` |
| `locked` | `set_mode` |

Attempting any action outside `allowed_actions` returns **HTTP `409 Conflict`** with:
```json
{"error":"Action 'add_item' is not allowed in mode 'Locked'. Allowed: [\"set_mode\"]"}
```

## 2. Typed Boundaries (`400 Bad Request`)
Each action variant enforces `#[serde(deny_unknown_fields)]` on `params`:
- `add_item`: `{"title": string (1..=120 chars)}` — extra keys rejected with `400`.
- `toggle_item`: `{"id": string}` — extra keys or unknown IDs rejected with `400`.
- `set_mode`: `{"mode": "draft" | "review" | "locked"}` — invalid modes rejected with `400`.
- `reset`: `{}` (empty object).

## 3. Idempotency & Optimistic Concurrency (`expected_seq`)
- **Non-idempotent transitions:** `add_item` creates a new `item-{seq+1}` on every accepted call, and `toggle_item` flips `done`.
- **Preventing stale races:** Pass `"expected_seq": <current_seq>` in `POST /action`. If another agent mutated state first (`state.seq != expected_seq`), `caselock` fails closed with **HTTP `409 Conflict`**:
  ```json
  {"error":"Stale expected_seq 0 (current seq is 1). Fetch GET /state and retry."}
  ```

## 4. Event-Driven Sync (`GET /events`)
Every `GET /events` SSE frame includes `id: <seq>`:
```text
id: 1
event: state
data: {"version":1,"seq":1,"mode":"draft",...}
```
On reconnect, compare the last seen `seq` against `GET /state` to detect any missed transitions.
