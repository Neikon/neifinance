#!/usr/bin/env bash
# Release version for HEAD: YY.M.D (no leading zeroes) plus a tag suffix.
# The k-th first-parent commit of the day on main gets no letter (k=1),
# then a, b, ..., z, aa. Deterministic for a given commit, so re-runs of
# the workflow recompute the same tag. Prints:
#   version=YY.M.D
#   tag=vYY.M.D[suffix]
set -euo pipefail

export TZ="${TZ:-Europe/Madrid}"

fmt='%cd'
date_fmt='--date=format-local:%Y-%m-%d'

head_date="$(git log -1 --format="$fmt" $date_fmt HEAD)"
count_today="$(git log --first-parent --format="$fmt" $date_fmt HEAD |
  awk -v d="$head_date" '$0 == d { c++ } END { print c + 0 }')"

yy="${head_date:2:2}"
mm=$((10#${head_date:5:2}))
dd=$((10#${head_date:8:2}))
version="$yy.$mm.$dd"

letters="abcdefghijklmnopqrstuvwxyz"
suffix=""
n=$((count_today - 1))
while [ "$n" -gt 0 ]; do
  n=$((n - 1))
  suffix="${letters:$((n % 26)):1}$suffix"
  n=$((n / 26))
done

printf 'version=%s\n' "$version"
printf 'tag=v%s%s\n' "$version" "$suffix"
