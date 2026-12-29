#!/usr/bin/env bash
# Run a guide as a reader would: its `bash` blocks in order, with each `rust` block saved as
# src/main.rs first. Every line of its `text` blocks must appear in the output.
#
# Usage: scripts/run_guide.sh docs/GETTING_STARTED.md
set -euo pipefail

guide=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

awk -v expected="$work/expected" '
    /^```/ && block != "" { if (block == "rust") print "END_OF_GUIDE_PROGRAM"; block = ""; next }
    /^```(bash|rust|text)/ {
        block = substr($0, 4, 4)
        if (block == "rust") print "cat > src/main.rs <<\"END_OF_GUIDE_PROGRAM\""
        next
    }
    /^```/ { print "unknown block: " $0 > "/dev/stderr"; exit 1 }
    block == "text" { print > expected; next }
    block != "" { print }
' "$guide" > "$work/steps.sh"

mkdir "$work/run"
(cd "$work/run" && bash -euo pipefail "$work/steps.sh") | tee "$work/output"

# Without expected lines, nothing would be checked.
[[ -s "$work/expected" ]]
while IFS= read -r line; do
    grep -Fxq -- "$line" "$work/output" || { echo "missing in the output: $line" >&2; exit 1; }
done < "$work/expected"
echo "The guide printed what it promises."
