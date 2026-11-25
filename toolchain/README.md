# Offline TypeScript toolchain

This directory contains a starter npm workspace and the 24 registry tarballs needed to install it. The tarballs occupy 32.64 MiB. Use Node.js 22.13+ and npm 10+ supplied by the host. A modern browser is required to run the web client.

## Install and verify

Copy this directory to a writable development location and run the following commands there. Keep `packages/` beside the lockfile.

```sh
npm ci --offline --ignore-scripts --no-audit --no-fund
node verify.mjs
```

`npm ci` uses local archive paths and verifies each archive against its SHA-512 digest. The smoke test type-checks a TSX entry point, bundles React and PixiJS for the browser using the WebAssembly edition of esbuild, and performs a WebSocket round trip over loopback. The temporary entry point is removed after the check. These steps were exercised using Node 22.22.2, npm 10.9.7, an empty npm cache, and an unreachable registry URL.

## Build the application

Use the installed local tools in the workspace. For example, after creating `tsconfig.json` and `src/client.tsx`, run the following.

```sh
node node_modules/typescript/bin/tsc --project tsconfig.json --noEmit
node node_modules/esbuild-wasm/bin/esbuild src/client.tsx --bundle --jsx=automatic --platform=browser --format=esm --outfile=dist/client.js
```

Serve the output with `node:http`. Connect browser clients using their native `WebSocket` and use the supplied `ws` library on the Node server. Node's built-in test runner is available through `node --test`. Type declarations for Node, WebSockets, React, React DOM, PixiJS, and its dependencies are installed locally. Bundle art and fonts with the app and resolve their paths relative to the app's own static server.

The manifest pins PixiJS 8.23.0, React and React DOM 19.3.1, ws 8.23.0, TypeScript 5.9.3, and esbuild-wasm 0.28.2. This TypeScript release ships its compiler as portable JavaScript. The build tool runs via WebAssembly on Node and has no platform-specific binary dependency. For versions, licenses, and original notice locations for the transitive dependencies, see [NOTICES.md](NOTICES.md). The archives were obtained from the [public npm registry](https://registry.npmjs.org/).
