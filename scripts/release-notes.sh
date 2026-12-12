#!/usr/bin/env bash
# Changelog for the GitHub release page: subjects of the non-merge commits
# since the previous release tag reachable from HEAD, minus pipeline noise
# (memory-graph reindex commits and "Release:" fixes). Prints markdown:
# a "Cambios desde <prev>" section plus the Full Changelog compare link.
# Env: RELEASE_TAG = tag being published (excluded as "previous" on re-runs
# once it exists); REPOSITORY_SLUG = owner/repo for the compare link
# (falls back to the origin remote).
set -euo pipefail

current_tag="${RELEASE_TAG:-}"
slug="${REPOSITORY_SLUG:-}"

if [ -z "$slug" ]; then
  remote_url="$(git remote get-url origin 2>/dev/null || true)"
  slug="$(printf '%s' "$remote_url" | sed -nE 's#.*github\.com[:/]([^/]+/[^/]+?)(\.git)?$#\1#p')"
fi

prev_tag=""
for tag in $(git tag --merged HEAD --sort=-v:refname); do
  if [ "$tag" != "$current_tag" ]; then
    prev_tag="$tag"
    break
  fi
done

range="HEAD"
if [ -n "$prev_tag" ]; then
  range="$prev_tag..HEAD"
fi

entries="$(git log --no-merges --format=%s "$range" |
  grep -v '^Reindexar el grafo' |
  grep -v '^Release:' |
  awk '!seen[$0]++' || true)"

if [ -n "$prev_tag" ]; then
  printf '## Cambios desde %s\n\n' "$prev_tag"
else
  printf '## Cambios\n\n'
fi

if [ -z "$entries" ]; then
  printf -- '- Sin cambios destacables.\n'
else
  while IFS= read -r subject; do
    printf -- '- %s\n' "$subject"
  done <<<"$entries"
fi

if [ -n "$prev_tag" ] && [ -n "$slug" ]; then
  target="${current_tag:-HEAD}"
  printf '\n**Full Changelog**: https://github.com/%s/compare/%s...%s\n' \
    "$slug" "$prev_tag" "$target"
fi
