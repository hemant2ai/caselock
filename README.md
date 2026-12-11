# detent

[![CI](https://github.com/hemant2ai/detent/actions/workflows/ci.yml/badge.svg)](https://github.com/hemant2ai/detent/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)

**`detent` is a deterministic Rust state-and-action harness that exposes an application's state, valid transitions, JSON Schema contract, and instant SSE state-sync over HTTP—with zero DOM scraping or UI emulation.**

---

## Endpoints

| Method & Path | Purpose |
|---|---|
| `GET /health` | Observability health check (`status`, `seq`, `mode`) |
| `GET /schema` | Strict JSON Schema ([`schema/state_action.schema.json`](schema/state_action.schema.json)) |
| `GET /state` | Current state snapshot + `allowed_actions` computed from current state |
| `POST /action` | Validate action + preconditions (`400`/`409` fail-closed), mutate state, broadcast SSE |
| `GET /events` | Server-Sent Events (`event: state`) pushing state snapshots instantly on change |
| `GET /` | Minimal read-only SSE observer |

---

## Quick Start

### Run Locally (Rust)
```bash
cargo build --release
./target/release/detent
```

### Run via Docker
```bash
docker build -t detent .
docker run -p 8080:8080 detent
```

### Example Interaction
```bash
# Inspect current state and allowed actions
curl -s http://127.0.0.1:8080/state

# Apply a deterministic transition
curl -s -X POST http://127.0.0.1:8080/action \
  -H "Content-Type: application/json" \
  -d '{"action":"add_item","params":{"title":"Verify schema"}}'

# Subscribe to instant state-sync events
curl -N http://127.0.0.1:8080/events
```

---

### Closed-Loop Mock Agent Client (`app/mock_agent.py`) & TypeScript Contracts
Strict TypeScript boundary interfaces live in [`contracts/detent.ts`](contracts/detent.ts) alongside [`schema/state_action.schema.json`](schema/state_action.schema.json).

Run the mock agent client against a live `detent` server (subscribes to `/events` SSE, sends JSON actions to `/action`, and verifies confirmed state + `409` rejection with zero DOM):
```bash
python app/mock_agent.py http://127.0.0.1:8080
```

---

## What `detent` Does Not Do
- **Does not scrape or emulate third-party GUIs:** Applications embed or expose the `detent` state-action contract directly instead of relying on pixels, DOM selectors, or simulated clicks.
- **Single-node in-memory state in v0.1:** State is held in memory (`Arc<Mutex<Hub>>`) without durable persistence across restarts.

## Run Tests
```bash
cargo test
cargo build --release
DETENT_BIN=./target/release/detent python -m unittest discover -s tests -v
```

## License
[Apache-2.0](LICENSE)
