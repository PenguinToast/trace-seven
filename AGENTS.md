Work on the game in `game/`. Keep the project documentation current, run the relevant checks, and commit completed changes. Only add tests for meaningful business logic. Leave saves, secrets and generated builds out of Git.

For every UI change, exercise all affected interactions across the [responsive UI checks](game/CHECKS.md#responsive-ui-checks), including short landscape phones and every iPhone Duo layout. Record what passed and any gaps.

For player-facing changes, update **What’s new** in `game/server/releases.ts` before committing. Give each new release a fresh `notesId` and a short title. Keep the bullets focused on what players can see or do. Combine changes shipping together, drop highlights from previous releases, and leave the ID alone for maintenance-only builds.

After game changes, restart this checkout’s local game server on port 4310 and verify it serves the updated build. A connected Chrome tab is expected. Restart without asking, and mention when the tab needs a refresh.

After the relevant checks pass, commit completed changes. Keep Git security hooks enabled. Force-pushing or amending a commit requires an explicit request.

On macOS, run `git config --global --bool --get traceseven.manualPush` before pushing. If it returns `true`, stop after committing and leave publication to the user unless they explicitly request a push.

On Windows, on Macs with the setting unset or false, and on all other systems, push the current branch to `origin` without asking.
