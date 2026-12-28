#!/usr/bin/env bash
set -euo pipefail
base=https://github.com/salione898909/syssim/releases/latest/download
if [[ -n ${SYSSIM_VERSION:-} ]]; then
    [[ "$SYSSIM_VERSION" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Expected SYSSIM_VERSION=vX.Y.Z' >&2; exit 1; }
    base="https://github.com/salione898909/syssim/releases/download/$SYSSIM_VERSION"
fi
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) asset=syssim-linux-x86_64.tar.gz ;;
    Linux-aarch64|Linux-arm64) asset=syssim-linux-aarch64.tar.gz ;;
    Darwin-arm64) asset=syssim-macos-aarch64.tar.gz ;;
    Darwin-x86_64) asset=syssim-macos-x86_64.tar.gz ;;
    *) echo 'Supported systems are Linux x86_64 or aarch64 and macOS arm64 or x86_64' >&2; exit 1 ;;
esac
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [[ -n ${SYSSIM_LOCAL_DIR:-} ]]; then
    # Explicit offline installation from an unpacked, trusted bundle.
    cp "$SYSSIM_LOCAL_DIR"/{SHA256SUMS.txt,syssim} "$tmp/"
    asset=syssim
else
    for file in SHA256SUMS.txt "$asset"; do
        curl --proto '=https' --proto-redir '=https' --fail --silent --show-error --location "$base/$file" -o "$tmp/$file"
    done
fi
cd "$tmp"
expected=$(awk -v name="$asset" 'NF==2 && $2==name {print $1}' SHA256SUMS.txt)
[[ "$expected" =~ ^[0-9a-f]{64}$ ]] || { echo 'Missing or ambiguous digest' >&2; exit 1; }
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$asset")
else
    actual=$(shasum -a 256 "$asset")
fi
[[ "${actual%% *}" == "$expected" ]] || { echo 'Checksum mismatch' >&2; exit 1; }
if [[ "$asset" != syssim ]]; then tar -xzf "$asset" syssim; fi
[[ -f syssim && ! -L syssim ]]
mkdir -p "$HOME/.local/bin"
install -m 755 syssim "$HOME/.local/bin/syssim"
echo 'Installed in $HOME/.local/bin. Run these commands in your shell.'
echo 'export PATH="$HOME/.local/bin:$PATH"'
echo 'syssim --version'
echo 'syssim init demo'
