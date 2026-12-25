# Source assets

[The lockfile](assets.lock.json) pins repository-relative paths, byte lengths and SHA-256 hashes. It includes compressed historical printings, original and translated cards, campaign artwork, release recordings, card text, language dictionaries, rulings, reference snapshots and selected deck records. The private R2 bucket stores the original bytes. The public CDN serves a separate set of processed files. A CDN download cannot replace the archive used by the build.

## Set up a checkout

Use Python 3.10 or newer. Obtain authorized source access or a complete matching source tree before building. The public repository alone is insufficient. Put the bucket-scoped S3 configuration in `~/.config/trace7/assets.json` outside the repository. Restrict the directory to the owner and the file to mode 0600 or the equivalent Windows ACL. It contains four JSON strings named `endpoint`, `bucket`, `access_key_id` and `secret_access_key`. The client accepts only the private `trace7-source-assets` bucket at the configured Cloudflare account and signs for region `auto`. Keep the values out of shells, logs and build contexts. Read-only access suffices for development. Authors need the separate publisher grant.

From the repository root, run the following in a POSIX shell. PowerShell uses the companion `assets.ps1` via `./assets`. If you run the game in WSL, make the configuration available to the WSL user too.

```sh
./assets sync
./assets verify
./play
```

After setup, `git pull` and `./play` are enough. The launcher compares the lock to the last successful sync, restores changes and rebuilds the browser when the lock differs from the last successful build. An unchanged lock skips source scanning and network access. Run `./assets sync` explicitly to repair missing files. Use `./assets verify` for a full local check, including unpublished additions. New checkouts share a content cache under `~/.cache/trace7/sources-v1`. Files are copied independently so editing one worktree cannot change the cache or another checkout. Keep the cache private. The source tool uses only the Python standard library. First-time npm and Cargo setup still requires the corresponding dependencies.

## Publish a change

Sync before editing. Keep local copies of unpublished originals. A sync stops before replacing a file whose bytes differ from both the last installed version and the new lock. Save conflicting edits outside the checkout, restore missing files with `./assets sync`, then reapply the edits to the new versions. Git stash alone does not protect ignored files.

```sh
./assets publish
./assets verify
git diff -- game/assets.lock.json
git add game/assets.lock.json
git commit -m "Update campaign artwork"
```

Publication scans [the allowed source paths](deploy/source_assets.py). The publisher excludes voice auditions and arbitrary design files. It groups identical files by digest, creates new objects under `sha256/<first two digits>/<digest>` with `If-None-Match: *`, and reads them back for verification before replacing the lock. An interrupted upload can leave an unused object. Retrying is safe. Use `./assets publish --remove-missing` only after checking every missing path. This removes paths from the next lock while retaining their objects. Never run a public-media retention job against this bucket.

After editing language packs, include the new lock with the code or release note entry. For a new source type, update the allowlist and Git ignore rules together. Check the Docker input selection if the build needs it. Do not add secrets, generated bundles, local experiments or saves to any source collection.

## Reproduce a release

Check out the desired revision and run `./assets sync`, then `./assets verify`. Older locks continue to address their exact objects. Revisions from before the first lock need the corresponding private pre-migration archive. Use the old-to-new commit map and restore the original revision in an isolated checkout with no push remote. Never merge pre-migration history or force-add originals back to the public repository.

CI verifies the checked-out lock against the release commit, rejects Git-tracked originals and fetches the exact source set into the ephemeral build workspace. The protected build and deployment steps each receive the read-only `TRACE7_SOURCE_R2` JSON secret. The Docker build receives files only. The release handoff distinguishes direct files from generated ones. On a missing direct file, the deployment runner verifies the release pin against the handoff, restores just that file, then applies the normal public upload and readback checks. Generated printings, public retention and rollback continue through the [release pipeline](deploy/README.md).

On the repository’s build runner, `TRACE7_MEDIA_CACHE/sources-v1/` holds disposable copies of the raw objects. Every job scheduled on that pool can read them. Only schedule trusted jobs there. Each build verifies the size and hash before copying a hit and fetches missing or corrupt objects. An absent or full volume still permits a verified build. The runner evicts obsolete digests from this directory only. Developer caches, the old Git cache and R2 history stay independent.

Use the [private source verification workflow](../.github/workflows/source-assets.yml) for a fresh BuildKit build, offline handoff and sample missing-file recovery without publishing. It uses the same verified source cache as the release. Do not expose credentials to pull requests or make private source directories into Actions artifacts.
