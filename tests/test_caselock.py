import json
import os
import subprocess
import time
import unittest
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CASELOCK_BIN = os.environ.get("CASELOCK_BIN")


class TestCaselockContract(unittest.TestCase):
    def test_schema_and_file_presence(self) -> None:
        schema = json.loads((ROOT / "schema" / "state_action.schema.json").read_text(encoding="utf-8"))
        self.assertEqual(schema["properties"]["state"]["properties"]["version"]["const"], 1)
        self.assertIn("add_item", schema["properties"]["action_request"]["properties"]["action"]["enum"])

    @unittest.skipUnless(CASELOCK_BIN, "Set CASELOCK_BIN to run live HTTP/SSE integration tests against compiled binary")
    def test_live_http_actions_and_sse_sync(self) -> None:
        env = dict(os.environ, CASELOCK_ADDR="127.0.0.1:18080")
        proc = subprocess.Popen([CASELOCK_BIN], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            # Wait for /health
            for _ in range(30):
                try:
                    with urllib.request.urlopen("http://127.0.0.1:18080/health", timeout=1) as r:
                        if r.status == 200:
                            break
                except Exception:
                    time.sleep(0.1)

            # Open SSE stream on /events before mutating
            sse = urllib.request.urlopen("http://127.0.0.1:18080/events", timeout=5)
            init_id = sse.readline().decode()
            init_ev = sse.readline().decode()
            init_data = sse.readline().decode()
            sse.readline()
            self.assertIn("id: 0", init_id)
            self.assertIn("event: state", init_ev)
            self.assertEqual(json.loads(init_data.removeprefix("data: "))["seq"], 0)

            # POST valid action with expected_seq=0 -> instant SSE push
            req = urllib.request.Request(
                "http://127.0.0.1:18080/action",
                data=json.dumps({"expected_seq": 0, "action": "add_item", "params": {"title": "Ship caselock"}}).encode(),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=2) as r:
                res = json.loads(r.read().decode())
                self.assertEqual(res["seq"], 1)

            ev2_id = sse.readline().decode()
            ev2 = sse.readline().decode()
            data2 = sse.readline().decode()
            sse.readline()
            self.assertIn("id: 1", ev2_id)
            self.assertIn("event: state", ev2)
            self.assertEqual(json.loads(data2.removeprefix("data: "))["seq"], 1)
            sse.close()

            # Stale expected_seq=0 must fail with 409 Conflict
            stale_req = urllib.request.Request(
                "http://127.0.0.1:18080/action",
                data=json.dumps({"expected_seq": 0, "action": "toggle_item", "params": {"id": "item-1"}}).encode(),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with self.assertRaises(urllib.error.HTTPError) as stale_ctx:
                urllib.request.urlopen(stale_req, timeout=2)
            self.assertEqual(stale_ctx.exception.code, 409)

            # Extra unknown field inside params must fail with 400 Bad Request
            extra_req = urllib.request.Request(
                "http://127.0.0.1:18080/action",
                data=json.dumps({"action": "add_item", "params": {"title": "Valid", "extra": 1}}).encode(),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with self.assertRaises(urllib.error.HTTPError) as extra_ctx:
                urllib.request.urlopen(extra_req, timeout=2)
            self.assertEqual(extra_ctx.exception.code, 400)

            # Lock state and verify disallowed action returns 409
            lock_req = urllib.request.Request(
                "http://127.0.0.1:18080/action",
                data=json.dumps({"action": "set_mode", "params": {"mode": "locked"}}).encode(),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            urllib.request.urlopen(lock_req, timeout=2).close()

            bad_req = urllib.request.Request(
                "http://127.0.0.1:18080/action",
                data=json.dumps({"action": "add_item", "params": {"title": "Blocked"}}).encode(),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with self.assertRaises(urllib.error.HTTPError) as ctx:
                urllib.request.urlopen(bad_req, timeout=2)
            self.assertEqual(ctx.exception.code, 409)
        finally:
            proc.terminate()
            proc.wait(timeout=3)


if __name__ == "__main__":
    unittest.main()
