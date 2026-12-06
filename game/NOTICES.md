# npm dependency notices

The [lockfile](package-lock.json) records the version, integrity digest and declared license of each npm package used by Trace Seven. After `npm ci`, each package’s notice files are in its directory under `node_modules/`. Include the applicable licenses and notices when redistributing dependencies.

| Packages | License | Files in the package directory |
| --- | --- | --- |
| `@opentelemetry/*` | Apache-2.0 | `LICENSE` |
| `typescript` | Apache-2.0 | `LICENSE.txt`, `ThirdPartyNoticeText.txt` |
| `pg-int8`, `split2` | ISC | `LICENSE` |
| `@types/*`, `aws4fetch`, `csstype`, `react`, `react-dom`, `scheduler`, `undici-types`, `ws`, `xtend` | MIT | `LICENSE` |
| `esbuild-wasm`, `jose` | MIT | `LICENSE.md` |
| `pg`, `pg-cloudflare`, `pg-connection-string`, `pg-pool`, `pg-protocol` | MIT | `LICENSE` |
| `postgres-array`, `postgres-bytea`, `postgres-date`, `postgres-interval` | MIT | `license` |
| `pg-types`, `pgpass` | MIT | License declared in `package.json`, no separate file included |
