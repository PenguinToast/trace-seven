# Optional TypeScript workshop

This starter workspace is for building a browser client with React and PixiJS. To play Netrunner or work on the existing game, follow the [game setup guide](../game/README.md). The workshop needs Node.js 22.13+, npm 10+ and a modern browser.

## Install and verify

Run these commands inside `toolchain/` or a writable copy of it. The first installation needs access to the [npm registry](https://registry.npmjs.org/).

```sh
npm ci --ignore-scripts --no-audit --no-fund
node verify.mjs
```

`npm ci` installs the versions in [package-lock.json](package-lock.json) and verifies each download against its recorded digest. To reinstall offline, add `--offline` if the npm cache already contains every required package.

The smoke test runs locally. It type-checks a temporary TSX entry point, bundles React and PixiJS for the browser using the WebAssembly edition of esbuild, and sends a WebSocket message over loopback. It removes the temporary entry point afterward.

## Build the application

Use the installed local tools in the workspace. For example, after creating `tsconfig.json` and `src/client.tsx`, run the following.

```sh
node node_modules/typescript/bin/tsc --project tsconfig.json --noEmit
node node_modules/esbuild-wasm/bin/esbuild src/client.tsx --bundle --jsx=automatic --platform=browser --format=esm --outfile=dist/client.js
```

Serve the output with `node:http`. Connect browser clients using their native `WebSocket` and use the supplied `ws` library on the Node server. Node's built-in test runner is available through `node --test`. Type declarations for Node, WebSockets, React, React DOM, PixiJS, and its dependencies are installed locally. Bundle art and fonts with the app and resolve their paths relative to the app's own static server.

The TypeScript compiler runs as JavaScript and esbuild runs as WebAssembly on Node. See [package.json](package.json) for direct dependencies and [NOTICES.md](NOTICES.md) for versions, licenses and notice locations.
