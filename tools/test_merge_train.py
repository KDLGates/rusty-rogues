import io
import json
import os
import re
import threading
import unittest
from contextlib import redirect_stdout
from http.server import BaseHTTPRequestHandler, HTTPServer
from unittest import mock

import merge_train as mt

FIXTURE = os.path.join(os.path.dirname(__file__), "merge_train_fixtures", "open-prs-2026-10-06.json")


def pr(number, **kw):
    base = dict(
        number=number,
        title=f"PR {number}",
        draft=False,
        fork=False,
        labels=[],
        head_sha=f"{number:040x}",
        head_ref=f"pr-{number}",
        node_id=f"PR_{number}",
        mergeable=True,
        behind_by=0,
        auto_merge=False,
        ci="green",
        ci_url=None,
    )
    base.update(kw)
    return base


def by_number(entries):
    return {e["number"]: e for e in entries}


def run(status, conclusion=None, created="2026-10-06T00:00:00Z"):
    return {"status": status, "conclusion": conclusion, "created_at": created}


class SummarizeRuns(unittest.TestCase):
    def test_no_runs(self):
        self.assertEqual(mt.summarize_runs([]), "none")

    def test_any_active_run_is_pending(self):
        self.assertEqual(mt.summarize_runs([run("completed", "success"), run("in_progress")]), "pending")
        self.assertEqual(mt.summarize_runs([run("queued")]), "pending")

    def test_latest_completed_run_decides(self):
        old_red = run("completed", "failure", "2026-10-06T01:00:00Z")
        new_green = run("completed", "success", "2026-10-06T02:00:00Z")
        self.assertEqual(mt.summarize_runs([old_red, new_green]), "green")
        self.assertEqual(mt.summarize_runs([new_green, run("completed", "failure", "2026-10-06T03:00:00Z")]), "red")

    def test_cancelled_is_not_green(self):
        self.assertEqual(mt.summarize_runs([run("completed", "cancelled")]), "red")


class Ordering(unittest.TestCase):
    def test_lowest_number_is_next_and_the_rest_queue_in_order(self):
        e = by_number(mt.plan([pr(46), pr(38), pr(44)]))
        self.assertEqual([x["number"] for x in mt.plan([pr(46), pr(38), pr(44)])], [38, 44, 46])
        self.assertEqual(e[38]["state"], "next")
        self.assertEqual(e[44]["note"], "waits for #38")
        self.assertEqual(e[46]["note"], "waits for #44")

    def test_only_the_head_ever_has_an_action_to_merge(self):
        entries = mt.plan([pr(38, ci="pending"), pr(44), pr(45)])
        self.assertEqual([e["action"] for e in entries], ["wait_ci", None, None])

    def test_green_up_to_date_head_merges(self):
        self.assertEqual(mt.plan([pr(38), pr(44)])[0]["action"], "merge")

    def test_head_states(self):
        cases = [
            (dict(mergeable=False, behind_by=1), "fix_conflict"),
            (dict(behind_by=2, ci="red"), "update"),
            (dict(ci="red"), "fix_ci"),
            (dict(ci="none"), "run_ci"),
            (dict(ci="pending"), "wait_ci"),
            (dict(mergeable=None), "wait_mergeable"),
        ]
        for fields, expected in cases:
            with self.subTest(fields=fields):
                self.assertEqual(mt.plan([pr(38, **fields)])[0]["action"], expected)

    def test_a_conflicted_head_holds_the_line(self):
        entries = mt.plan([pr(38, mergeable=False), pr(44)])
        self.assertEqual(entries[0]["action"], "fix_conflict")
        self.assertIsNone(entries[1]["action"])
        self.assertIn("train:conflict", entries[0]["labels"])

    def test_labels(self):
        e = by_number(mt.plan([pr(38, ci="red"), pr(44, mergeable=False), pr(45)]))
        self.assertEqual(e[38]["labels"], {"train:next", "train:red"})
        self.assertEqual(e[44]["labels"], {"train:queued", "train:conflict"})
        self.assertEqual(e[45]["labels"], {"train:queued"})

    def test_drafts_and_skip_label_are_not_waited_for(self):
        e = by_number(mt.plan([pr(38, draft=True), pr(44, labels=["train:skip"]), pr(45), pr(46)]))
        self.assertEqual(e[38]["state"], "skipped")
        self.assertEqual(e[44]["state"], "skipped")
        self.assertEqual(e[45]["state"], "next")
        self.assertEqual(e[46]["note"], "waits for #45")
        self.assertEqual(e[38]["labels"], set())

    def test_fork_prs_are_skipped(self):
        self.assertEqual(mt.plan([pr(38, fork=True)])[0]["state"], "skipped")

    def test_auto_merge_behind_the_head_is_switched_off(self):
        # What went wrong with #41: auto-merge landed it while #38 and #39 were still open.
        e = by_number(mt.plan([pr(38, ci="pending"), pr(41, auto_merge=True)]))
        self.assertEqual(e[41]["action"], "disable_auto_merge")
        self.assertEqual(e[38]["action"], "wait_ci")

    def test_auto_merge_on_the_head_is_left_alone(self):
        self.assertEqual(mt.plan([pr(38, auto_merge=True)])[0]["action"], "merge")

    def test_empty_queue(self):
        self.assertEqual(mt.plan([]), [])


class RealPullRequests(unittest.TestCase):
    """The PRs open on 2026-10-06; CI and mergeability are simulated."""

    def setUp(self):
        with open(FIXTURE) as f:
            self.prs = json.load(f)["prs"]

    def test_plan_puts_38_first_and_skips_the_draft(self):
        entries = mt.plan(self.prs)
        self.assertEqual([(e["number"], e["state"]) for e in entries], [
            (38, "next"), (44, "queued"), (45, "queued"), (46, "queued"), (47, "skipped"),
        ])

    def test_simulation_merges_in_ascending_order_and_never_the_draft(self):
        log = mt.simulate(self.prs)
        merged = [n for action, n in log if action == "merge"]
        self.assertEqual(merged, [38, 44, 45, 46])
        self.assertEqual(log[0], ("disable_auto_merge", 45))

    def test_simulation_stops_at_a_conflict_and_merges_nothing_behind_it(self):
        self.prs[1]["mergeable"] = False  # #44 conflicts
        log = mt.simulate(self.prs)
        self.assertEqual([n for action, n in log if action == "merge"], [38])
        self.assertEqual(log[-1], ("fix_conflict", 44))

    def test_simulation_stops_at_red_ci(self):
        self.prs[0]["ci"] = "red"
        self.prs[0]["behind_by"] = 0
        self.assertEqual(mt.simulate(self.prs)[-1], ("fix_ci", 38))


class FakeGitHub(BaseHTTPRequestHandler):
    """Just enough of the GitHub API for one live run; the class holds state and records the calls."""

    calls = []
    prs = {}

    def log_message(self, *args):
        pass

    def reply(self, status, body=None):
        raw = json.dumps(body).encode() if body is not None else b""
        self.send_response(status)
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def handle_any(self, method):
        length = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(length)) if length else None
        path = self.path.split("?")[0]
        query = self.path.partition("?")[2]
        type(self).calls.append((method, path, body))
        prs = type(self).prs
        r = "/repos/o/r"
        if method == "GET" and path == f"{r}/labels":
            return self.reply(200, [])
        if method == "GET" and path == f"{r}/pulls":
            return self.reply(200, [{"number": n} for n in sorted(prs)])
        if m := re.fullmatch(rf"{r}/pulls/(\d+)", path):
            p = prs[int(m[1])]
            return self.reply(200, {
                "number": p["number"], "title": p["title"], "draft": False, "labels": [{"name": x} for x in p["labels"]],
                "head": {"sha": p["sha"], "ref": f"pr-{p['number']}", "repo": {"full_name": "o/r"}},
                "node_id": f"PR_{p['number']}", "mergeable": True, "auto_merge": {} if p["auto"] else None,
            })
        if m := re.fullmatch(rf"{r}/compare/main\.\.\.(\w+)", path):
            behind = next(p["behind"] for p in prs.values() if p["sha"] == m[1])
            return self.reply(200, {"behind_by": behind})
        if path == f"{r}/actions/workflows/ci.yml/runs":
            sha = query.split("head_sha=")[1].split("&")[0]
            ci = next((p["ci"] for p in prs.values() if p["sha"] == sha), None)
            runs = [] if ci is None else [
                {"status": "completed", "conclusion": ci, "created_at": "2026-10-06T00:00:00Z", "html_url": "u"}
            ]
            return self.reply(200, {"workflow_runs": runs})
        if method == "PUT" and path.endswith("/merge"):
            n = int(path.split("/")[-2])
            prs.pop(n)
            for p in prs.values():
                p["behind"] += 1
            return self.reply(200, {"merged": True})
        if method == "PUT" and path.endswith("/update-branch"):
            p = prs[int(path.split("/")[-2])]
            p["sha"], p["behind"], p["ci"] = p["sha"] + "1", 0, None
            return self.reply(202, {"message": "Updating pull request branch."})
        if method == "GET" and path.endswith("/comments"):
            return self.reply(200, [])
        if method == "GET" and path == f"{r}/issues":
            return self.reply(200, [])
        return self.reply(201 if method == "POST" else 204 if method == "DELETE" else 200, {})

    do_GET = lambda self: self.handle_any("GET")  # noqa: E731
    do_POST = lambda self: self.handle_any("POST")  # noqa: E731
    do_PUT = lambda self: self.handle_any("PUT")  # noqa: E731
    do_PATCH = lambda self: self.handle_any("PATCH")  # noqa: E731
    do_DELETE = lambda self: self.handle_any("DELETE")  # noqa: E731


class LiveRun(unittest.TestCase):
    """mt.run_live against a fake API: merges the head, updates the next, switches off stray auto-merge."""

    def start(self, prs, mode="on"):
        FakeGitHub.calls, FakeGitHub.prs = [], prs
        server = HTTPServer(("127.0.0.1", 0), FakeGitHub)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        env = {"GITHUB_REPOSITORY": "o/r", "GITHUB_TOKEN": "t", "GITHUB_API_URL": f"http://127.0.0.1:{server.server_port}"}
        with mock.patch.dict(os.environ, env), mock.patch.object(mt.time, "sleep"), redirect_stdout(io.StringIO()):
            mt.run_live(mode, "main")
        return [(m, p) for m, p, _ in FakeGitHub.calls if m != "GET"], [b for _, _, b in FakeGitHub.calls]

    @staticmethod
    def fake_pr(n, **kw):
        return {"number": n, "title": f"PR {n}", "labels": [], "sha": f"a{n}", "behind": 0, "ci": "success", "auto": False, **kw}

    def test_merges_the_head_then_brings_the_next_up_to_date_and_starts_its_ci(self):
        prs = {38: self.fake_pr(38), 44: self.fake_pr(44), 45: self.fake_pr(45, auto=True)}
        writes, _ = self.start(prs)
        r = "/repos/o/r"
        self.assertIn(("PUT", f"{r}/pulls/38/merge"), writes)
        merge_call = next(c for c in FakeGitHub.calls if c[1].endswith("/38/merge"))
        self.assertEqual(merge_call[2], {"merge_method": "merge", "sha": "a38"})
        self.assertLess(writes.index(("PUT", f"{r}/pulls/38/merge")), writes.index(("PUT", f"{r}/pulls/44/update-branch")))
        self.assertIn(("POST", f"{r}/actions/workflows/ci.yml/dispatches"), writes)
        self.assertIn(("POST", f"{r}/issues/44/labels"), writes)
        self.assertIn(("POST", "/graphql"), writes)
        self.assertFalse([w for w in writes if w[1].endswith("/45/merge") or w[1].endswith("/45/update-branch")])

    def test_dry_run_changes_nothing(self):
        writes, _ = self.start({38: self.fake_pr(38), 44: self.fake_pr(44)}, mode="dry-run")
        self.assertEqual(writes, [])

    def test_red_head_is_commented_on_once_and_nothing_merges(self):
        writes, _ = self.start({38: self.fake_pr(38, ci="failure"), 44: self.fake_pr(44)})
        self.assertFalse([w for w in writes if w[0] == "PUT"])
        self.assertIn(("POST", "/repos/o/r/issues/38/comments"), writes)


class Report(unittest.TestCase):
    def test_report_lists_every_pr_in_order(self):
        text = mt.render_report(mt.plan([pr(44), pr(38, ci="red")]), "on", "main")
        self.assertLess(text.index("#38"), text.index("#44"))
        self.assertIn("`train:red`", text)


if __name__ == "__main__":
    unittest.main()
