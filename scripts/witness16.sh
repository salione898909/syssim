#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
index=$(git rev-parse --git-path index.lock)
if [[ -e "$index" ]]; then
    echo "Git index.lock exists at $index. Check for active Git operations before retrying. Nothing published." >&2
    exit 2
fi
exec python3 scripts/witness16.py "$@"
