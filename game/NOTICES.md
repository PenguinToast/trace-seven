# License and dependency notices

The [AGPL-3.0-only license](../LICENSE) covers the original Trace Seven source code. Dependencies and third-party works keep their own terms. The Barlow and Barlow Condensed fonts and their derivatives are covered by the [Barlow](public/barlow-OFL.txt) and [Barlow Condensed](public/barlowcondensed-OFL.txt) notices. See the [reference index](../reference/README.md) for the card and rules sources. Private storage does not change the rights to those materials.

## npm dependencies

The [lockfile](package-lock.json) records the version, integrity digest and declared license of each npm package used by Trace Seven. After `npm ci`, each package’s notice files are in its directory under `node_modules/`. Include the applicable licenses and notices when redistributing dependencies.

| Packages | License | Files in the package directory |
| --- | --- | --- |
| `typescript` | Apache-2.0 | `LICENSE.txt`, `ThirdPartyNoticeText.txt` |
| `@webgpu/types` | BSD-3-Clause | `LICENSE` |
| `pg-int8`, `split2` | ISC | `LICENSE` |
| `@types/*`, `csstype`, `react`, `react-dom`, `scheduler`, `undici-types`, `ws`, `xtend` | MIT | `LICENSE` |
| `esbuild-wasm` | MIT | `LICENSE.md` |
| `pg`, `pg-cloudflare`, `pg-connection-string`, `pg-pool`, `pg-protocol` | MIT | `LICENSE` |
| `postgres-array`, `postgres-bytea`, `postgres-date`, `postgres-interval` | MIT | `license` |
| `pg-types`, `pgpass` | MIT | License declared in `package.json`, no separate file included |

When updating dependencies, compare every package in the lockfile, including development and transitive dependencies, with the installed notice files. Keep the filename capitalization from each package.
