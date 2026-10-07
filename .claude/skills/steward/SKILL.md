---
name: steward
description: How a session drives its own PR here. PRs merge in ascending number order, by the session itself after local checks while Actions is down, or through the merge train when it is installed.
---

# Driving a PR in Rusty Rogues

## While GitHub Actions is unavailable (current)

Actions can't run (billing), CI is not required, and branch protection on `main` is off. Local checks
are the evidence. Kris's decision (2026-10-07): sessions merge their own PRs in queue order.

1. **Wait your turn.** Merge only when every lower-numbered open, non-draft PR has merged or closed.
   Look at `gh api "repos/KDLGates/rusty-rogues/pulls?state=open"` and read `merged`/`state` of the
   ones below you. Don't poll for events; if you are not next, say where you are and end your turn,
   and the coordinator tells you when the PR before yours has landed.
2. **Update.** Merge `main` into your branch (no rebase, no force-push) and resolve conflicts.
3. **Check locally:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
   Never skip or disable a test.
4. **Merge** over REST (GraphQL is blocked): `gh api -X PUT repos/KDLGates/rusty-rogues/pulls/<n>/merge
   -f merge_method=merge -f sha=<head sha>`. A `409` means the head moved: re-fetch and retry. Keep
   auto-merge off. Then tell the coordinator it landed so the next PR can go.
5. A draft is not waited for and is not merged; mark it ready when it is.

A red or "unstable" Actions status is expected and not a reason to wait.

## When the merge train is installed

PRs merge into `main` through the merge train (`tools/merge-train.workflow.yml`, installed at
`.github/workflows/merge-train.yml`; design in `docs/merge-train.md`). It runs on its own schedule and
on every CI result, merge and PR event, so **no session waits on another PR, polls CI, or relays
merges**. Your job is to keep your own PR healthy and to react when the train labels it.

## The rules of the line

- PRs merge one at a time, lowest number first. A PR waits until every lower-numbered open,
  non-draft PR has merged or closed. A draft does not block the line and is never merged; mark
  your PR ready when it is.
- With the train: only the PR at the front is brought up to date with `main` and tested, and the
  train merges it itself when it is up to date, green and mergeable. Don't merge it by hand, and don't
  rely on auto-merge: the train switches it off on any PR that is not at the front.
- Never open a PR on top of another PR's branch. Base everything on `main`; the line handles order.

## Labels the train sets (train installed only)

| Label | Meaning | What you do |
|---|---|---|
| `train:next` | Front of the line. | Nothing. It is being updated, tested and merged. |
| `train:queued` | Waiting behind a lower-numbered PR. | Nothing. |
| `train:conflict` | Conflicts with `main`. | Merge `main` into your branch (no rebase, no force-push), resolve, run the three CI checks locally (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`), push. A conflict on a queued PR may recur after the PRs ahead merge, so resolve it, then leave it. |
| `train:red` | CI failed on the current head. | Read the failing run (linked in the train's comment), reproduce locally, fix the cause, push. Never skip or disable a test. |
| `train:skip` | Set by a person: the train ignores this PR. | Nothing. |

A conflicted or red PR at the front holds the whole line, so fix `train:conflict` and `train:red`
first, whatever else you are doing. A push is picked up by the next train run with no action from you.

## Finding out what happened

- Where you stand: read your PR's labels, or the open issue labelled `merge-train` ("Merge train:
  queue and CI status"), which lists every open PR in order with its CI state and next step.
- CI detail from a session: `gh pr checks` and `gh pr view` use GraphQL, which Claude sessions are
  blocked from, so use REST: `gh api repos/KDLGates/rusty-rogues/actions/runs?head_sha=<sha>` for the
  run, `gh run view <id> --log-failed` for the log, and `gh api repos/KDLGates/rusty-rogues/pulls/<n>`
  for `mergeable_state`. Auto-merge, review threads and ready-for-review have `.../pulls/<n>/ccr/...`
  routes (see the error text GraphQL returns).
- Whether your PR merged: read the PR (`merged`/`state`). Do not wait for an event for it.
- Merged PRs mean `main` moved. The train merges `main` into the next PR itself; you only act on
  `train:conflict` or `train:red`.

## If the train seems stuck

Treat a PR as stuck when it has been `train:next` for more than about 30 minutes with no CI running,
no `train:red`/`train:conflict`, and no comment from the train. Tell the user in one line, linking
the runs at `https://github.com/KDLGates/rusty-rogues/actions/workflows/merge-train.yml`; do not merge
by hand or work around the order, and never push an empty commit or close and reopen the PR to kick CI.
If no open PR carries any `train:*` label at all, the train is not installed or still in `dry-run`
mode; say that instead.
