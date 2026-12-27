# SysSim for VS Code

This local extension activates on .infra, .prof and .op files in trusted workspaces. It ships a bundled client and starts the separate SysSim 0.8 CLI with the lsp argument. It needs no network connection to run.

1. Install the CLI or set the user setting `syssim.executable` to its full path.
2. Copy this directory as `syssim-local.syssim-0.8.0` under `%USERPROFILE%\.vscode\extensions` on Windows or `~/.vscode/extensions` on Linux and macOS. Reload VS Code. Alternatively, use the extension development path command in the main README.
3. Open a starter project and select cluster.infra. Hover over a service, press F12 in a route, or run Format Document. The SysSim output channel shows client startup errors.

The client uses full-document sync. The server reads local imports from disk and prefers unsaved editor buffers. Keep a single main cluster in each project directory. Diagnostics are compiler diagnostics. Monthly costs are static estimates, excluding simulated egress.

To rebuild extension.js with Node and npm, run `npm ci` then `npm run build`. License notices for bundled libraries are in THIRD_PARTY_NOTICES.txt.
