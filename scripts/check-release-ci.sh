#!/bin/sh
# Release gate: the commit to be released passed CI on main.
#
#   GH_REPO=owner/name sh scripts/check-release-ci.sh <full commit sha>
#
# Finds the ci workflow's run for the push of this commit to main (the newest, if it was pushed more than once) and
# passes only if that run has finished and every job of its latest attempt succeeded, test, rust, swift and
# swift-debug among them. A run re-run with failed jobs counts by its latest attempt; one being re-run is still
# running. Fails, saying why, when there is no such run (the commit was never the head of a push to main, or CI
# skipped it), the run is queued or running, or a job did not succeed. Needs gh and jq, and a token that can read
# Actions (GH_TOKEN).
set -eu

sha="${1:-}"
repo="${GH_REPO:-${GITHUB_REPOSITORY:-}}"
required="test rust swift swift-debug"

fail() {
  if [ -n "${GITHUB_ACTIONS:-}" ]; then
    printf '::error title=CI on main::%s\n' "$1"
  fi
  printf '%s\n' "$1" >&2
  exit 1
}

printf '%s\n' "$sha" | grep -Eq '^[0-9a-f]{40}$' || fail "usage: check-release-ci.sh <full 40-hex commit sha>, not '$sha'"
[ -n "$repo" ] || fail "GH_REPO (or GITHUB_REPOSITORY) must name the repository, owner/name"

runs="$(gh api "repos/$repo/actions/workflows/ci.yml/runs?head_sha=$sha&event=push&branch=main&per_page=100")" ||
  fail "could not list the ci runs for $sha (see the gh error above)"
run="$(printf '%s' "$runs" | jq -c --arg sha "$sha" --arg repo "$repo" '
  [.workflow_runs[]
    | select(.head_sha == $sha and .event == "push" and .head_branch == "main"
      and .path == ".github/workflows/ci.yml" and (.head_repository.full_name // "" | ascii_downcase) == ($repo | ascii_downcase))]
  | sort_by(.run_number) | last')"
[ "$run" != null ] ||
  fail "no ci run for a push of $sha to main: it was never the newest commit of a push to main (only those get a run), or CI skipped it. Tag a commit CI ran on."

id="$(printf '%s' "$run" | jq -r .id)"
url="$(printf '%s' "$run" | jq -r .html_url)"
attempt="$(printf '%s' "$run" | jq -r .run_attempt)"
status="$(printf '%s' "$run" | jq -r .status)"
conclusion="$(printf '%s' "$run" | jq -r '.conclusion // "none"')"
echo "ci run $id, attempt $attempt, for $sha on main: $status, $conclusion ($url)"

[ "$status" = completed ] ||
  fail "ci run $id for $sha on main is $status (attempt $attempt): wait for it to finish green, then re-run this workflow. $url"

jobs="$(gh api "repos/$repo/actions/runs/$id/jobs?filter=latest&per_page=100")" ||
  fail "could not list the jobs of ci run $id (see the gh error above)"
printf '%s' "$jobs" | jq -r '.jobs[] | "  \(.name): \(.status), \(.conclusion // "none")"'

failed="$(printf '%s' "$jobs" | jq -r '[.jobs[] | select(.status != "completed" or .conclusion != "success") | .name] | join("; ")')"
[ -z "$failed" ] ||
  fail "ci run $id for $sha on main ($conclusion) has jobs that did not succeed: $failed. Re-run them (gh run rerun $id --failed) or fix main, then re-run this workflow. $url"
for name in $required; do
  printf '%s' "$jobs" | jq -e --arg name "$name" 'any(.jobs[]; .name == $name)' > /dev/null ||
    fail "ci run $id for $sha on main has no '$name' job: the release needs each of these to have run: $required. $url"
done
[ "$conclusion" = success ] ||
  fail "ci run $id for $sha on main concluded $conclusion. $url"
echo "CI passed on main for $sha: run $id, attempt $attempt, every job succeeded."
