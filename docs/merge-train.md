# Merge train

> **Status (2026-10-07):** not installed. Sessions merge their own PRs in ascending order after local checks
> (`.claude/skills/steward/SKILL.md`). This page is the design for automating that. Since 2026-12-25 CI runs
> only by hand and on Linux, to stay inside the free Actions minutes, and the train would start it for every PR.

Open PRs land on `main` one at a time in ascending number order. A PR waits until every
lower-numbered open PR has merged or closed. This is a GitHub Actions workflow plus a script, so it
does not depend on any Claude session waking up.

For sessions driving PRs, the procedure is `.claude/skills/steward/SKILL.md`. This page is for the
person running the repo.

## How it works

`tools/merge_train.py` runs on every trigger (push to `main`, a CI run finishing, a PR event, a
10-minute schedule, or by hand). Each run reads all open PRs from GitHub and decides from scratch;
it keeps no state, so a trigger that never fires is caught by the next one.

1. Drafts, forks and PRs labelled `train:skip` are ignored: the line neither waits for them nor
   merges them. The remaining PRs form the line, lowest number first.
2. Only the PR at the front acts. It is, in order of checks:
   - conflicting with `main`: labelled `train:conflict` and commented on; its owner resolves it.
   - behind `main`: `main` is merged in with GitHub's update-branch, then CI is started on the new
     commit (see Limits).
   - CI red on the current commit: `train:red` and a comment; its owner fixes it.
   - no CI yet / CI running: start it / wait.
   - up to date, green, mergeable: merged with a merge commit (the repo's existing style, set with
     `MERGE_TRAIN_METHOD`). The run then moves on to the next PR in the same run.
3. Every other PR is `train:queued`. If it has auto-merge on, the train switches it off and says so,
   because auto-merge lands a PR whenever its own checks pass, which is how #41 merged ahead of #38.
4. Each run rewrites the labels, the run summary, and a tracking issue labelled `merge-train` that
   lists every PR in order with its CI state, so sessions can see the queue in one place.

"CI green" means the latest `ci.yml` run for the PR's head commit succeeded, and the head already
contains `main`, so the commit that merges is the commit that was tested.

## Install

The Claude GitHub app cannot create files under `.github/workflows/`, so the workflow ships as
`tools/merge-train.workflow.yml`. A person installs it once, either way:

- In the browser: open the file on `main`, click the pencil, change the filename to
  `.github/workflows/merge-train.yml` and commit.
- Or locally: `git mv tools/merge-train.workflow.yml .github/workflows/merge-train.yml`, commit, push.

Then switch it on. Until then it only plans (`dry-run`) and writes nothing to the PRs:

1. Run it by hand first (Actions, Merge train, Run workflow, mode `dry-run`) and read the table in
   the run summary.
2. Set the repository variable `MERGE_TRAIN` to `on` (Settings, Secrets and variables, Actions,
   Variables). Set it to `off` at any time to stop the train; `main` is never touched by anything
   else it does.

Settings it relies on: Actions enabled, and merge commits allowed. If branch protection requires
reviews or checks, the train respects it: a refused merge is commented on the PR and the PR stays at the
front, so approve it and the next run merges it.

## Limits, and what covers them

- **Pushes made with the workflow token do not start workflows.** The update-branch merge commit
  therefore does not start CI by itself, so the train starts `ci.yml` on that branch with
  `workflow_dispatch`. Its checks appear on the PR like any other run. (A personal access token would
  avoid this but means storing a secret.)
- **Conflicts cannot be resolved from Actions.** The train labels and comments; the owning session
  merges `main` in and pushes, and the push is the next trigger.
- **A conflicted or red PR at the front holds the line**, by design. A person can put `train:skip` on it
  to let the others through, or close it.
- **GitHub's native merge queue is not an option here:** it is only offered on organization-owned
  repositories. This replaces it for one repository.
- **Every update of `main` re-tests the next PR**, so the line moves at the speed of
  one CI run per PR. That is the cost of merging only commits that were tested on top of `main`.
- **Scheduled runs can be delayed by GitHub**, and a run is cancelled if it exceeds 15 minutes.
  The script stops after 8 merges per run and the next trigger carries on.
- Only PRs targeting `main` from branches in this repository are handled. Dependabot's weekly PRs
  join the line like any other.

## Trying it offline

```
python3 tools/merge_train.py --fixture tools/merge_train_fixtures/open-prs-2026-10-06.json --simulate
python3 -m unittest discover -s tools -p 'test_merge_train.py'
```

The fixture is the set of PRs that were open on 2026-10-06 (#38, #44, #45, #46, and #47 as a draft)
with CI and mergeability simulated. The tests cover the ordering, each stop condition, and a full
live run against a fake GitHub API.
