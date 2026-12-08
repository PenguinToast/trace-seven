Work on the game in `game/`. Keep the project documentation current, run the relevant checks, and commit completed changes. Only add tests for meaningful business logic. Leave saves, secrets and generated builds out of Git.

For every UI change, exercise all affected interactions across the [responsive UI checks](game/CHECKS.md#responsive-ui-checks), including short landscape phones and every iPhone Duo layout. Record what passed and any gaps.

For each player-facing change, append one object to [What’s new](game/server/releaseNotes.json) before committing. Use a unique lowercase hyphenated `id`, a short `title` and a `changes` array of bullets about what players can see or do. Translate the title and bullets in all 12 languages. Leave committed entries in place and unchanged, even after a failed or skipped build. Production combines unpublished entries automatically. Maintenance-only changes need no entry.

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
