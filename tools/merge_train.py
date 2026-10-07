#!/usr/bin/env python3
"""Merge train: lands open PRs on main one at a time, lowest number first.

Run by .github/workflows/merge-train.yml. Every run reads the whole state from GitHub and decides
from scratch, so a missed event costs nothing: the next run (a CI result, a merge, a PR event, or
the 10-minute schedule) catches up. The ordering lives in plan(), which is pure and unit tested.

  python3 tools/merge_train.py                       # live; mode from $MERGE_TRAIN (off|dry-run|on)
  python3 tools/merge_train.py --fixture F           # print the plan for PRs saved in F (offline)
  python3 tools/merge_train.py --fixture F --simulate  # play the whole queue out against F

Needs GITHUB_TOKEN and GITHUB_REPOSITORY when live. See docs/merge-train.md.
"""

import argparse
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

CI_WORKFLOW = "ci.yml"
MODES = ("off", "dry-run", "on")

# Labels the train owns and rewrites every run. `train:skip` is set by people and never touched.
LABELS = {
    "train:next": ("0e8a16", "Head of the merge train: merges once it is up to date and CI is green"),
    "train:queued": ("c5def5", "Waiting for every lower-numbered open PR to merge or close"),
    "train:conflict": ("d93f0b", "Conflicts with main: the owning session merges main in and pushes"),
    "train:red": ("b60205", "CI failed on the current head: the owning session fixes it and pushes"),
}
SKIP_LABEL = "train:skip"
TRACKING_LABEL = "merge-train"
TRACKING_COLOR = "5319e7"
MAX_ROUNDS = 8


# ---------------------------------------------------------------------------------------------
# Pure logic

def summarize_runs(runs):
    """CI state of one commit from its CI workflow runs: green, pending, red or none."""
    if not runs:
        return "none"
    if any(r["status"] != "completed" for r in runs):
        return "pending"
    latest = max(runs, key=lambda r: r["created_at"])
    return "green" if latest["conclusion"] == "success" else "red"


def skip_reason(pr):
    if pr.get("fork"):
        return "fork"
    if pr["draft"]:
        return "draft"
    if SKIP_LABEL in pr["labels"]:
        return SKIP_LABEL
    return None


def head_action(pr):
    """What the train does for the PR at the front of the line."""
    if pr["mergeable"] is False:
        return "fix_conflict"
    if pr["behind_by"] > 0:
        return "update"
    if pr["ci"] == "red":
        return "fix_ci"
    if pr["ci"] == "none":
        return "run_ci"
    if pr["ci"] == "pending":
        return "wait_ci"
    if pr["mergeable"] is None:
        return "wait_mergeable"
    return "merge"


NOTES = {
    "merge": "up to date and green: merging",
    "update": "behind main: merging main in, then running CI",
    "run_ci": "no CI on this commit: starting it",
    "wait_ci": "CI running",
    "wait_mergeable": "GitHub is still computing mergeability",
    "fix_conflict": "conflicts with main: waiting for its session to resolve",
    "fix_ci": "CI failed: waiting for its session to fix",
}


def plan(prs):
    """Entries for every open PR in ascending order.

    Each PR is one of: skipped (draft, fork or train:skip: the line neither waits for it nor merges
    it), next (the lowest-numbered of the rest) or queued (waiting behind the one before it). Only
    `next` ever merges, so a higher number can never land first. `labels` is the managed label set
    the PR should carry; `action` is what to do about it now.
    """
    entries = []
    prev = None
    for pr in sorted(prs, key=lambda p: p["number"]):
        why = skip_reason(pr)
        entry = {"number": pr["number"], "title": pr["title"], "ci": pr["ci"], "labels": set(), "action": None}
        if why:
            entry.update(state="skipped", note=why)
        elif prev is None:
            action = head_action(pr)
            entry.update(state="next", action=action, note=NOTES[action], labels={"train:next"})
        else:
            entry.update(state="queued", note=f"waits for #{prev}", labels={"train:queued"})
            if pr["auto_merge"]:
                entry.update(action="disable_auto_merge", note=f"waits for #{prev}; auto-merge switched off")
        if not why:
            if pr["mergeable"] is False:
                entry["labels"].add("train:conflict")
            if pr["ci"] == "red":
                entry["labels"].add("train:red")
            prev = pr["number"]
        entries.append(entry)
    return entries


def simulate(prs, max_steps=200):
    """Play the queue out assuming CI always passes. Returns the log of (action, PR number)."""
    prs = [dict(p) for p in prs]
    log = []
    for _ in range(max_steps):
        entries = plan(prs)
        by_number = {p["number"]: p for p in prs}
        for e in entries:
            if e["action"] == "disable_auto_merge":
                by_number[e["number"]]["auto_merge"] = False
                log.append(("disable_auto_merge", e["number"]))
        head = next((e for e in entries if e["state"] == "next"), None)
        if head is None:
            break
        n, action = head["number"], head["action"]
        pr = by_number[n]
        if action == "merge":
            log.append(("merge", n))
            prs.remove(pr)
            for other in prs:
                other["behind_by"] += 1
                other["ci"] = "none"
        elif action == "update":
            log.append(("update", n))
            pr["behind_by"], pr["ci"] = 0, "none"
        elif action == "run_ci":
            log.append(("run_ci", n))
            pr["ci"] = "pending"
        elif action == "wait_ci":
            pr["ci"] = "green"
        else:
            log.append((action, n))
            break
    return log


def render_text(entries):
    rows = [f"{'pos':>3}  {'PR':<5} {'state':<8} {'ci':<8} next step"]
    pos = 0
    for e in entries:
        if e["state"] != "skipped":
            pos += 1
        rows.append(
            f"{pos if e['state'] != 'skipped' else '-':>3}  #{e['number']:<4} {e['state']:<8} {e['ci']:<8} {e['note']}"
        )
    return "\n".join(rows)


def render_report(entries, mode, base):
    lines = [
        f"Merge train into `{base}` (mode `{mode}`). Lowest-numbered PR goes first; each waits for every "
        "lower-numbered open PR to merge or close. Rewritten by the workflow; see `docs/merge-train.md`.",
        "",
    ]
    if not entries:
        return "\n".join(lines + ["No open PRs."])
    lines += ["| PR | State | CI | Next step |", "|---|---|---|---|"]
    for e in entries:
        flags = " ".join(f"`{x}`" for x in sorted(e["labels"] - {"train:next", "train:queued"}))
        title = e["title"].replace("|", "\\|")
        lines.append(f"| #{e['number']} {title} | {e['state']} {flags} | {e['ci']} | {e['note']} |")
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# GitHub

class GitHub:
    def __init__(self, token, repo):
        self.token = token
        self.repo = repo
        self.api = os.environ.get("GITHUB_API_URL", "https://api.github.com")

    def request(self, method, path, body=None):
        """Returns (status, parsed JSON or None). Retries transient failures; other errors are returned."""
        data = json.dumps(body).encode() if body is not None else None
        for attempt in range(4):
            req = urllib.request.Request(self.api + path, data=data, method=method)
            req.add_header("Authorization", f"Bearer {self.token}")
            req.add_header("Accept", "application/vnd.github+json")
            req.add_header("X-GitHub-Api-Version", "2022-11-28")
            try:
                with urllib.request.urlopen(req, timeout=30) as resp:
                    raw = resp.read()
                    return resp.status, (json.loads(raw) if raw else None)
            except urllib.error.HTTPError as err:
                raw = err.read()
                if err.code < 500 or attempt == 3:
                    try:
                        return err.code, json.loads(raw) if raw else None
                    except ValueError:
                        return err.code, {"message": raw.decode(errors="replace")}
            except urllib.error.URLError:
                if attempt == 3:
                    raise
            time.sleep(2 ** attempt)

    def get(self, path):
        status, body = self.request("GET", path)
        if status != 200:
            raise RuntimeError(f"GET {path}: {status} {body}")
        return body

    def pages(self, path):
        sep = "&" if "?" in path else "?"
        page = 1
        while True:
            items = self.get(f"{path}{sep}per_page=100&page={page}")
            yield from items
            if len(items) < 100:
                return
            page += 1


def load_prs(gh, base):
    prs = []
    for listed in gh.pages(f"/repos/{gh.repo}/pulls?state=open&base={base}"):
        n = listed["number"]
        for _ in range(4):
            pr = gh.get(f"/repos/{gh.repo}/pulls/{n}")
            if pr["mergeable"] is not None:
                break
            time.sleep(3)
        head_repo = (pr["head"].get("repo") or {}).get("full_name")
        sha = pr["head"]["sha"]
        cmp = gh.get(f"/repos/{gh.repo}/compare/{base}...{sha}")
        runs = gh.get(f"/repos/{gh.repo}/actions/workflows/{CI_WORKFLOW}/runs?head_sha={sha}&per_page=20")
        runs = runs["workflow_runs"]
        latest = max(runs, key=lambda r: r["created_at"], default=None)
        prs.append(
            {
                "number": n,
                "title": pr["title"],
                "draft": pr["draft"],
                "fork": head_repo != gh.repo,
                "labels": [lab["name"] for lab in pr["labels"]],
                "head_sha": sha,
                "head_ref": pr["head"]["ref"],
                "node_id": pr["node_id"],
                "mergeable": pr["mergeable"],
                "behind_by": cmp["behind_by"],
                "auto_merge": pr["auto_merge"] is not None,
                "ci": summarize_runs(runs),
                "ci_url": latest["html_url"] if latest else None,
            }
        )
    return prs


def ensure_labels(gh):
    have = {lab["name"] for lab in gh.pages(f"/repos/{gh.repo}/labels")}
    wanted = {name: spec for name, spec in LABELS.items()}
    wanted[SKIP_LABEL] = ("ededed", "Set by a person: the merge train neither waits for this PR nor merges it")
    wanted[TRACKING_LABEL] = (TRACKING_COLOR, "Tracking issue kept up to date by the merge train")
    for name, (color, description) in wanted.items():
        if name not in have:
            gh.request("POST", f"/repos/{gh.repo}/labels", {"name": name, "color": color, "description": description})


def sync_labels(gh, pr, entry):
    current = set(pr["labels"]) & set(LABELS)
    for name in sorted(entry["labels"] - current):
        gh.request("POST", f"/repos/{gh.repo}/issues/{pr['number']}/labels", {"labels": [name]})
    for name in sorted(current - entry["labels"]):
        gh.request("DELETE", f"/repos/{gh.repo}/issues/{pr['number']}/labels/{urllib.parse.quote(name)}")


def comment_once(gh, number, marker, text):
    tag = f"<!-- merge-train:{marker} -->"
    for c in gh.pages(f"/repos/{gh.repo}/issues/{number}/comments"):
        if tag in c["body"]:
            return
    footer = "\n\n_Posted by the merge train workflow (`docs/merge-train.md`)._"
    gh.request("POST", f"/repos/{gh.repo}/issues/{number}/comments", {"body": f"{tag}\n{text}{footer}"})


def disable_auto_merge(gh, pr):
    query = "mutation($id: ID!) { disablePullRequestAutoMerge(input: {pullRequestId: $id}) { clientMutationId } }"
    gh.request("POST", "/graphql", {"query": query, "variables": {"id": pr["node_id"]}})
    comment_once(
        gh,
        pr["number"],
        "auto-merge",
        "Auto-merge switched off. PRs merge in ascending number order through the merge train, so this one "
        "merges on its own once every lower-numbered open PR has merged or closed. Nothing to do.",
    )


def dispatch_ci(gh, pr):
    """Pushes made with the workflow token do not start CI, so start it by hand on the branch."""
    runs = gh.get(f"/repos/{gh.repo}/actions/workflows/{CI_WORKFLOW}/runs?head_sha={pr['head_sha']}&per_page=20")
    if any(r["status"] != "completed" for r in runs["workflow_runs"]):
        return
    gh.request("POST", f"/repos/{gh.repo}/actions/workflows/{CI_WORKFLOW}/dispatches", {"ref": pr["head_ref"]})


def update_branch(gh, pr):
    status, body = gh.request(
        "PUT", f"/repos/{gh.repo}/pulls/{pr['number']}/update-branch", {"expected_head_sha": pr["head_sha"]}
    )
    if status == 422:
        return f"conflict: {body and body.get('message')}"
    if status != 202:
        return f"update-branch failed: {status} {body}"
    for _ in range(6):  # the merge commit lands asynchronously
        time.sleep(5)
        fresh = gh.get(f"/repos/{gh.repo}/pulls/{pr['number']}")
        if fresh["head"]["sha"] != pr["head_sha"]:
            dispatch_ci(gh, {**pr, "head_sha": fresh["head"]["sha"]})
            return "updated"
    return "update pending"  # a later run starts CI on the new commit


def merge(gh, pr):
    method = os.environ.get("MERGE_TRAIN_METHOD", "merge")
    status, body = gh.request(
        "PUT", f"/repos/{gh.repo}/pulls/{pr['number']}/merge", {"merge_method": method, "sha": pr["head_sha"]}
    )
    return status, (body or {}).get("message", "")


def act_on_head(gh, entry, pr, notes):
    """Does the head's action. Returns True if main moved, so the caller should plan again."""
    action, n = entry["action"], pr["number"]
    sha = pr["head_sha"][:7]
    if action == "merge":
        status, message = merge(gh, pr)
        if status == 200:
            notes.append(f"merged #{n}")
            return True
        notes.append(f"#{n}: merge refused ({status}): {message}")
        comment_once(gh, n, f"refused:{pr['head_sha']}", f"The train tried to merge this ({sha}) and GitHub refused: {message}")
    elif action == "update":
        result = update_branch(gh, pr)
        notes.append(f"#{n}: {result}")
        if result.startswith("conflict"):
            comment_conflict(gh, pr)
    elif action == "run_ci":
        dispatch_ci(gh, pr)
        notes.append(f"#{n}: started CI")
    elif action == "fix_conflict":
        comment_conflict(gh, pr)
    elif action == "fix_ci":
        link = f" ([run]({pr['ci_url']}))" if pr["ci_url"] else ""
        comment_once(
            gh,
            n,
            f"red:{pr['head_sha']}",
            f"CI failed on {sha}{link}, and this PR is next in the merge train, so everything behind it is waiting. "
            "The owning session should fix it and push; the train picks it up on the push.",
        )
    return False


def comment_conflict(gh, pr):
    comment_once(
        gh,
        pr["number"],
        f"conflict:{pr['head_sha']}",
        f"This PR is next in the merge train but conflicts with `main` ({pr['head_sha'][:7]}). The owning session "
        "should merge `main` into the branch, resolve, run fmt, clippy and the tests, and push; the train picks "
        "it up on the push.",
    )


def sync_tracking_issue(gh, body):
    found = list(gh.pages(f"/repos/{gh.repo}/issues?labels={TRACKING_LABEL}&state=open"))
    found = [i for i in found if "pull_request" not in i]
    if found:
        if found[0]["body"] != body:
            gh.request("PATCH", f"/repos/{gh.repo}/issues/{found[0]['number']}", {"body": body})
    else:
        gh.request(
            "POST",
            f"/repos/{gh.repo}/issues",
            {"title": "Merge train: queue and CI status", "body": body, "labels": [TRACKING_LABEL]},
        )


def run_live(mode, base):
    repo = os.environ["GITHUB_REPOSITORY"]
    gh = GitHub(os.environ["GITHUB_TOKEN"], repo)
    notes = []
    live = mode == "on"
    if live:
        ensure_labels(gh)
    for _ in range(MAX_ROUNDS if live else 1):
        prs = load_prs(gh, base)
        entries = plan(prs)
        by_number = {p["number"]: p for p in prs}
        moved = False
        if live:
            for e in entries:
                pr = by_number[e["number"]]
                sync_labels(gh, pr, e)
                if e["action"] == "disable_auto_merge":
                    disable_auto_merge(gh, pr)
                    notes.append(f"#{pr['number']}: auto-merge switched off")
            head = next((e for e in entries if e["state"] == "next"), None)
            if head:
                moved = act_on_head(gh, head, by_number[head["number"]], notes)
        if not moved:
            break
    text = render_text(entries)
    print(text)
    for note in notes:
        print(note)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as f:
            f.write(f"### Merge train ({mode})\n\n```\n{text}\n```\n" + "".join(f"- {n}\n" for n in notes))
    if live:
        try:
            sync_tracking_issue(gh, render_report(entries, mode, base))
        except RuntimeError as err:  # e.g. issues are disabled on the repo
            print(f"No tracking issue: {err}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--fixture", help="JSON list of PR states; plan offline instead of calling GitHub")
    parser.add_argument("--simulate", action="store_true", help="with --fixture: play the queue out to the end")
    parser.add_argument("--mode", choices=MODES, help="default: $MERGE_TRAIN, else dry-run")
    parser.add_argument("--base", default=os.environ.get("MERGE_TRAIN_BASE", "main"))
    args = parser.parse_args()
    mode = args.mode or os.environ.get("MERGE_TRAIN") or "dry-run"
    if mode not in MODES:
        sys.exit(f"MERGE_TRAIN must be one of {MODES}, not {mode!r}")
    if args.fixture:
        with open(args.fixture) as f:
            prs = json.load(f)["prs"]
        print(render_text(plan(prs)))
        if args.simulate:
            print("\nPlayed out, assuming CI passes:")
            for action, n in simulate(prs):
                print(f"  {action:<20} #{n}")
        return
    if mode == "off":
        print("Merge train is off (MERGE_TRAIN=off).")
        return
    run_live(mode, args.base)


if __name__ == "__main__":
    main()
