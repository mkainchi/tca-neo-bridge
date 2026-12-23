#!/usr/bin/env bash
# Fails when a pull request, issue, comment, commit message or tracked file
# exposes an AI session or attribution. Rules: AGENTS.md.
# Never prints the matching text: workflow logs are public.
set -euo pipefail

event=${GITHUB_EVENT_PATH:?}
# Real identifiers only, so documentation can still show "session_…".
session='session_[0-9A-Za-z]{16,}'
mention='claude|anthropic'
failed=0

report() {
  echo "::error::$1"
  failed=1
}

# Names of the guideline files are not attribution.
check_text() { # <where> <text>
  local text
  text=$(sed -E 's/CLAUDE\.md|\.claude\///g' <<<"$2")
  if grep -qE "$session" <<<"$text"; then
    report "$1 contains an AI session identifier. Remove it. If it was in an edited description or comment, also delete the old revision from its edit history."
  elif grep -qiE "$mention" <<<"$text"; then
    report "$1 mentions an AI assistant. Remove the mention (see AGENTS.md)."
  fi
}

check_text "The title or description" \
  "$(jq -r '(.pull_request // .issue) | "\(.title // "")\n\(.body // "")"' "$event")"
check_text "The comment or review" \
  "$(jq -r '(.comment // .review).body // ""' "$event")"

number=$(jq -r '.pull_request.number // empty' "$event")
if [ -n "$number" ]; then
  commits=$(gh api --paginate "repos/$GITHUB_REPOSITORY/pulls/$number/commits?per_page=100" \
    --jq '.[] | [.sha[0:7], ([.commit.message, .commit.author.name, .commit.author.email, .commit.committer.name, .commit.committer.email] | join("\n") | @base64)] | @tsv')
  while IFS=$'\t' read -r sha message; do
    [ -z "$sha" ] || check_text "The message or author of commit $sha" "$(base64 -d <<<"$message")"
  done <<<"$commits"
fi

while IFS= read -r file; do
  [ -z "$file" ] || report "$file contains an AI session identifier."
done <<<"$(git grep -lIE "$session" || true)"

[ "$failed" -ne 0 ] || echo "No private references found."
exit "$failed"
