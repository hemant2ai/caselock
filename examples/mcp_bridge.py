"""Real stdio MCP server bridging Claude Desktop / Cursor (or airlock) to a live caselock server."""

from __future__ import annotations

import json
import os
import sys
import urllib.error
import urllib.request

CASELOCK_URL = os.environ.get("CASELOCK_URL", "http://127.0.0.1:8080").rstrip("/")

TOOLS = [
    {
        "name": "caselock_get_state",
        "description": "Read current caselock AppState including seq and allowed_actions.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "caselock_apply_action",
        "description": "Apply a state-machine action (add_item, toggle_item, set_mode, reset) with optional expected_seq.",
        "inputSchema": {
            "type": "object",
            "required": ["action"],
            "properties": {
                "expected_seq": {"type": "integer"},
                "action": {"type": "string", "enum": ["add_item", "toggle_item", "set_mode", "reset"]},
                "params": {"type": "object"},
            },
        },
    },
]


def http_json(method: str, path: str, body: dict | None = None) -> tuple[int, dict]:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(
        f"{CASELOCK_URL}{path}",
        data=data,
        headers={"Content-Type": "application/json"} if data else {},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=5) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as exc:
        return exc.code, json.loads(exc.read().decode("utf-8"))


def main() -> None:
    for line in sys.stdin:
        if not line.strip():
            continue
        req = json.loads(line)
        rid, method = req.get("id"), req.get("method")
        if rid is None:
            continue

        if method == "initialize":
            result = {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "caselock-mcp", "version": "0.1.0"}}
        elif method == "tools/list":
            result = {"tools": TOOLS}
        elif method == "tools/call":
            params = req.get("params") or {}
            name = params.get("name")
            args = params.get("arguments") or {}
            if name == "caselock_get_state":
                _, data = http_json("GET", "/state")
                result = {"content": [{"type": "text", "text": json.dumps(data)}]}
            elif name == "caselock_apply_action":
                status, data = http_json("POST", "/action", args)
                result = {"content": [{"type": "text", "text": json.dumps({"http_status": status, **data})}], "isError": status >= 400}
            else:
                result = {"content": [{"type": "text", "text": f"Unknown tool: {name}"}], "isError": True}
        else:
            result = {}

        sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": rid, "result": result}) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
