"""Closed-loop mock agent client: subscribes to SSE /events, sends JSON actions, and prints confirmed state."""

from __future__ import annotations

import json
import sys
import urllib.error
import urllib.request


def post_action(base_url: str, action: str, params: dict | None = None) -> dict:
    payload = {"action": action, "params": params or {}}
    req = urllib.request.Request(
        f"{base_url}/action",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=5) as resp:
        return json.loads(resp.read().decode("utf-8"))


def read_sse_event(stream) -> dict:
    event_name = ""
    data_line = ""
    while True:
        raw = stream.readline().decode("utf-8")
        if not raw or raw in ("\n", "\r\n"):
            if data_line:
                return {"event": event_name, "state": json.loads(data_line)}
            continue
        if raw.startswith("event:"):
            event_name = raw.removeprefix("event:").strip()
        elif raw.startswith("data:"):
            data_line = raw.removeprefix("data:").strip()


def main() -> None:
    base_url = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8080"
    sse = urllib.request.urlopen(f"{base_url}/events", timeout=5)

    initial = read_sse_event(sse)
    print(f"[SSE] initial seq={initial['state']['seq']} mode={initial['state']['mode']}")

    for action, params in [
        ("add_item", {"title": "Run schema check"}),
        ("toggle_item", {"id": "item-1"}),
        ("set_mode", {"mode": "locked"}),
    ]:
        post_action(base_url, action, params)
        confirmed = read_sse_event(sse)
        st = confirmed["state"]
        print(f"[SSE] confirmed seq={st['seq']} action={st['last_action']} mode={st['mode']} allowed={st['allowed_actions']}")

    try:
        post_action(base_url, "add_item", {"title": "Should be rejected when locked"})
    except urllib.error.HTTPError as exc:
        print(f"[REJECTED HTTP {exc.code}] {exc.read().decode('utf-8')}")

    sse.close()


if __name__ == "__main__":
    main()
