# License and dependency notices

The [AGPL-3.0-only license](../LICENSE) covers the original Trace Seven source code. Dependencies and third-party works keep their own terms. The Barlow and Barlow Condensed fonts and their derivatives are covered by the [Barlow](public/barlow-OFL.txt) and [Barlow Condensed](public/barlowcondensed-OFL.txt) notices. See the [reference index](../reference/README.md) for the card and rules sources. Private storage does not change the rights to those materials.

## npm dependencies

The [lockfile](package-lock.json) records the version, integrity digest and declared license of each npm package used by Trace Seven. After `npm ci`, each package’s notice files are in its directory under `node_modules/`. Include the applicable licenses and notices when redistributing dependencies.

| Packages | License | Files in the package directory |
| --- | --- | --- |
| `@opentelemetry/*`, `ecdsa-sig-formatter` | Apache-2.0 | `LICENSE` |
| `typescript` | Apache-2.0 | `LICENSE.txt`, `ThirdPartyNoticeText.txt` |
| `@webgpu/types` | BSD-3-Clause | `LICENSE` |
| `buffer-equal-constant-time` | BSD-3-Clause | `LICENSE.txt` |
| `inherits`, `minimalistic-assert`, `pg-int8`, `split2` | ISC | `LICENSE` |
| `@types/*`, `aws4fetch`, `csstype`, `react`, `react-dom`, `scheduler`, `undici-types`, `ws`, `xtend` | MIT | `LICENSE` |
| `agent-base`, `asn1.js`, `bn.js`, `debug`, `https-proxy-agent`, `jwa`, `jws`, `safe-buffer`, `safer-buffer` | MIT | `LICENSE` |
| `esbuild-wasm`, `jose` | MIT | `LICENSE.md` |
| `ms` | MIT | `license.md` |
| `pg`, `pg-cloudflare`, `pg-connection-string`, `pg-pool`, `pg-protocol` | MIT | `LICENSE` |
| `postgres-array`, `postgres-bytea`, `postgres-date`, `postgres-interval` | MIT | `license` |
| `http_ece`, `pg-types`, `pgpass`, `proxy-agent-negotiate` | MIT | License declared in `package.json`, no separate file included |
| `web-push` | MPL-2.0 | `LICENSE` |

When updating dependencies, compare every package in the lockfile, including development and transitive dependencies, with the installed notice files. Keep the filename capitalization from each package.
