#!/usr/bin/env sh
# Prove an example's optimised code behaves exactly like the original.
#
#   examples/demo.sh python-sales-report
#   examples/demo.sh js-word-stats
#   examples/demo.sh js-word-stats broken   # a "harmless" change optguard catches
#
# Steps: generate input → install "before" → optguard baseline
#        → swap in "after" → optguard verify (fails if anything changed)
set -eu

name="${1:?usage: demo.sh <example-folder> [after|broken]}"
here="$(cd "$(dirname "$0")" && pwd)"
dir="$here/$name"
OPTGUARD="${OPTGUARD:-optguard}"

cd "$dir"
case "$name" in
  python-*) python3 gen_data.py ;;
  js-*) node gen_data.js ;;
esac

rm -rf work && mkdir work
cp before/* work/
echo "== baseline: original code =="
"$OPTGUARD" baseline

cp "${2:-after}"/* work/
echo
echo "== verify: optimised code =="
"$OPTGUARD" verify
