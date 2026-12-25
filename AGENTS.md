Work on the game in `game/`. Keep the project documentation current, run the relevant checks, and commit completed changes. Only add tests for meaningful business logic. Leave saves, secrets and generated builds out of Git.

Run `./assets sync` before working with [private sources](game/ASSETS.md) in a fresh checkout. After intentional changes to these files, including `game/data/languages/`, run `./assets publish`, verify the update with `./assets verify` and commit `game/assets.lock.json` with the related code. Keep local recordings, originals and credentials out of Git.

Use `cargo` and `./play` directly in a shell opened in the checkout. Keep Cargo targets separate per worktree. See [Rust builds across worktrees](game/rust/README.md#rust-builds-across-worktrees) for automatic mise trust on the Mac and how to check a stale shell.

Use the normal worktree target for repeat builds. Leave reusable outputs and shared caches alone, including Kache under `$TMPDIR`, Cargo's caches, incremental files, the running server and any baselines other sessions use. Never run a blanket `cargo clean`, `git clean` or sweep of temporary directories.

Each agent owns cleanup of its one-off builds and experiments, including failed or cancelled runs. Pass this rule to delegated agents. Use [private scratch](game/rust/README.md#disposable-experiments) or create a fresh directory with `mktemp -d` and record its exact path. Keep reusable files outside it. Save and verify compact benchmark results, per-deal data and reproduction details in a durable task-specific location outside scratch and Git. Extract any results or useful failure details from logs before discarding them.

Before handing back work, wait for all consumers, including subagents, then remove only your disposable targets, binary copies, temporary exports and full logs. Never infer ownership from a path, age or lack of open files. If ownership, reuse or activity is uncertain, leave the files in place. Report where the results live and any deferred cleanup with the reason and owner.

Choose tests by the behavior this task changes, even in a shared file or a dirty checkout. Start with the affected test files. Add a suite or integration check only for a specific risk those tests cannot cover. Explain the risk before expanding scope. Reserve full builds and test runs for release validation, broad changes that require them, or an explicit request. Leave CI and release checks intact.

For AI decisions and card hints, run the relevant AI scenarios and the deck comparisons needed to evaluate the change. Add a focused replay or browser parity check only if the change affects saved data or browser-specific behavior. A local server refresh alone does not call for a full build, database tests, a ruling audit or UI checks.

Before changing a rule, control or message, follow the [shared implementation paths](game/README.md#shared-implementation-paths) and [checks by area](game/CHECKS.md#choose-checks). Extend the shared helpers for missing cases. Preserve stable choices, seat visibility and localized card names. For performance work, compare first load and board updates under the same conditions. Investigate changed audit results before refreshing reviewed evidence.

For every UI change, exercise all affected interactions across the [responsive UI checks](game/CHECKS.md#responsive-ui-checks), including short landscape phones and every iPhone Duo layout. Record what passed and any gaps.

Before committing, decide whether a returning player needs to know what changed. Reserve [What’s new](game/server/releaseNotes.json) for features worth trying, changes to how people play and fixes for problems players would recognize. Skip minor polish, routine wording or translation edits and maintenance. If nothing qualifies, leave the catalog alone.

Group related changes into one entry. Read each bullet on its own under **Highlights**. It must say where the change applies and what’s different for the player. Omit incidental card names, walkthrough steps and details from test cases. Follow the [editorial guidelines and examples](game/README.md#writing-whats-new) before translating.

Append each entry with a unique lowercase hyphenated `id`, a short `title` and a nonempty `changes` array. Translate the title and bullets in all 12 languages. Leave committed entries in place and unchanged, even after a failed or skipped build. Production combines unpublished entries automatically.

Run `python3 -B game/deploy/check_release_notes.py` from the repository root to validate the append-only history and `npm run check` in `game/` for translations. Local games preview the newest entry. See [Publishing a release](game/README.md#publishing-a-release).

After game changes, restart this checkout’s local game server on port 4310 and verify it serves the updated build. A connected Chrome tab is expected. Restart without asking, and mention when the tab needs a refresh.

After the relevant checks pass, commit completed changes. Keep Git security hooks enabled. Force-pushing or amending a commit requires an explicit request.

On macOS, run `git config --global --bool --get traceseven.manualPush` before pushing. If it returns `true`, stop after committing and leave publication to the user unless they explicitly request a push.

On Windows, on Macs with the setting unset or false, and on all other systems, push the current branch to `origin` without asking.

## Production access on the Mac laptop only

Use these instructions only on the Mac laptop with both `~/.local/bin/trace7-kubectl` and `~/.local/bin/trace7-psql` installed. On the desktop, use its existing access instructions.

Both helpers open a temporary SSH tunnel through `penguintoast-mini` to reach the firewalled DigitalOcean API. They use context `do-sfo3-trace7` and namespace `trace7` without changing the default Kubernetes context. Keep the cluster-admin kubeconfig at `~/.kube/trace7-prod.yaml` private. Never print or commit it.

- List pods with `trace7-kubectl get pods`.
- Run a command in the game container with `trace7-kubectl exec deploy/trace7 -c game -- bun --version`. Replace `bun --version` with the desired command.
- Query production with `trace7-psql -c 'SELECT current_database(), current_user;'` or run `trace7-psql` interactively. It connects to the `trace7` database as `trace7_owner` through `trace7-postgres-0`. Sessions default to read-only.
- For an explicitly requested production migration, run `trace7-psql --write < migration.sql` with the reviewed SQL file. The `--write` flag must come first.
