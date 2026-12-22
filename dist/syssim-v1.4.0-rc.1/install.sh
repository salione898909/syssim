#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ! -f SHA256SUMS.txt ]]; then cd dist/syssim-v1.4.0-rc.1; fi
expected=$(awk '$2=="syssim"{print $1}' SHA256SUMS.txt)
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum syssim)
else
  actual=$(shasum -a 256 syssim)
fi
[[ -n "$expected" && "${actual%% *}" == "$expected" ]] || { echo 'Checksum mismatch' >&2; exit 1; }
mkdir -p "$HOME/.local/bin"
install -m 755 syssim "$HOME/.local/bin/syssim"
echo "Installed $HOME/.local/bin/syssim. Include $HOME/.local/bin in PATH."
