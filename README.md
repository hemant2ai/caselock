# caselock — CAS State-Action Harness for Agents

[![CI](https://github.com/hemant2ai/caselock/actions/workflows/ci.yml/badge.svg)](https://github.com/hemant2ai/caselock/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)

**`caselock` is a deterministic Rust state-and-action harness that exposes an application's state, valid transitions, Compare-And-Swap (`expected_seq`) locking, JSON Schema contract, and instant SSE state-sync over HTTP—with zero DOM scraping or UI emulation.**

---

## Endpoints & Transition Semantics

Full state-machine rules, `expected_seq` optimistic concurrency, `409 Conflict` payloads, and SSE `id: <seq>` ordering are documented in [`docs/SEMANTICS.md`](docs/SEMANTICS.md).

| Method & Path | Purpose |
|---|---|
| `GET /health` | Observability health check (`status`, `seq`, `mode`) |
| `GET /schema` | Strict JSON Schema ([`schema/state_action.schema.json`](schema/state_action.schema.json)) |
| `GET /state` | Current state snapshot + `allowed_actions` computed from current state |
| `POST /action` | Validate typed action, `expected_seq`, and preconditions (`400`/`409` fail-closed), broadcast SSE |
| `GET /events` | Server-Sent Events (`id: <seq>`, `event: state`) pushing snapshots instantly on change |
| `GET /` | Minimal read-only SSE observer |

---

## Quick Start & Real MCP Integration

### Run Locally or via Docker
```bash
cargo build --release
./target/release/caselock
# or: docker build -t caselock . && docker run -p 8080:8080 caselock
```

### Connect Claude Desktop / Cursor (`examples/mcp_bridge.py`)
[`examples/mcp_bridge.py`](examples/mcp_bridge.py) exposes `caselock_get_state` and `caselock_apply_action` as a standard `stdio` MCP server (and can be wrapped with [`airlock`](https://github.com/hemant2ai/airlock)):
```json
{
  "mcpServers": {
    "caselock": {
      "command": "python",
      "args": ["/path/to/examples/mcp_bridge.py"],
      "env": { "CASELOCK_URL": "http://127.0.0.1:8080" }
    }
  }
}
```

### Closed-Loop Mock Client & TypeScript Contracts
Strict TypeScript boundary interfaces live in [`contracts/caselock.ts`](contracts/caselock.ts):
```bash
python app/mock_agent.py http://127.0.0.1:8080
```

---

## Limitations & Persistence Roadmap
- **Does not scrape or emulate third-party GUIs:** Applications embed or expose the `caselock` state-action contract directly rather than simulating clicks.
- **In-memory v0.1 state:** State lives in memory (`Arc<Mutex<Hub>>`) and resets on restart. Planned v0.2 persistence: append-only SQLite / WAL event log replaying `(seq, action, params)` on startup.

## Run Tests
```bash
cargo test
cargo build --release
CASELOCK_BIN=./target/release/caselock python -m unittest discover -s tests -v
```

## License
[Apache-2.0](LICENSE)
