# detent — Typed State-Action Harness for Agents

[![CI](https://github.com/hemant2ai/detent/actions/workflows/ci.yml/badge.svg)](https://github.com/hemant2ai/detent/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)

**`detent` (`hemant2ai/detent`) is a deterministic Rust state-and-action harness that exposes an application's state, valid transitions, optimistic `expected_seq` locking, JSON Schema contract, and instant SSE state-sync over HTTP—with zero DOM scraping or UI emulation.**

---

## Name Disambiguation & Comparison

Several unrelated projects also use the name `detent`. Choose the right tool for your use case:

| Project | What It Is | Use Instead Of `hemant2ai/detent` When You Need… |
|---|---|---|
| **`hemant2ai/detent`** *(this repo)* | **Typed state-action harness + SSE state sync (Rust)** | Deterministic state-machine transitions (`409` on stale/invalid state) & MCP/HTTP agent control |
| `imbue-ai/detent` | Fine-grained HTTP permissions for AI agents (TS) | Outbound HTTP request allowlisting in TypeScript |
| `digitaldrywood/detent` | Board-driven agentic work orchestrator (Go) | Orchestrating coding agents over GitHub Projects boards |
| `detent.build` | Hosted workflow/runtime | Managed cloud workflow hosting |
| `handleui/detent` | Local GitHub Actions runner & auto-fixer | Running/fixing GitHub Actions workflows locally |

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
./target/release/detent
# or: docker build -t detent . && docker run -p 8080:8080 detent
```

### Connect Claude Desktop / Cursor (`examples/mcp_bridge.py`)
[`examples/mcp_bridge.py`](examples/mcp_bridge.py) exposes `detent_get_state` and `detent_apply_action` as a standard `stdio` MCP server (and can be wrapped with [`airlock`](https://github.com/hemant2ai/airlock)):
```json
{
  "mcpServers": {
    "detent": {
      "command": "python",
      "args": ["/path/to/examples/mcp_bridge.py"],
      "env": { "DETENT_URL": "http://127.0.0.1:8080" }
    }
  }
}
```

### Closed-Loop Mock Client & TypeScript Contracts
Strict TypeScript boundary interfaces live in [`contracts/detent.ts`](contracts/detent.ts):
```bash
python app/mock_agent.py http://127.0.0.1:8080
```

---

## Limitations & Persistence Roadmap
- **Does not scrape or emulate third-party GUIs:** Applications embed or expose the `detent` state-action contract directly rather than simulating clicks.
- **In-memory v0.1 state:** State lives in memory (`Arc<Mutex<Hub>>`) and resets on restart. Planned v0.2 persistence: append-only SQLite / WAL event log replaying `(seq, action, params)` on startup.

## Run Tests
```bash
cargo test
cargo build --release
DETENT_BIN=./target/release/detent python -m unittest discover -s tests -v
```

## License
[Apache-2.0](LICENSE)
