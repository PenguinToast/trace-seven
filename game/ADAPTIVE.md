# Retired Adaptive difficulty

[Skirmish and campaign opponents](AI.md) use Easy, Medium or Hard. An older Adaptive setting opens on **Medium**. The bot no longer estimates player skill or changes difficulty between turns. Only Hard Skirmish receives the opposing starting decklist.

## Existing games

- [Loading a resumable solo match](rust/server/src/native/matches/bot.rs) converts the old level to Medium and drops obsolete skill estimates. The opponent becomes Operator. Expired and completed matches keep their original result.
- A rematch starts at Medium. Rewinding a completed Adaptive game to a playable position resumes on Medium. [Rewind recovery](rust/server/src/native/matches/bot/tests/saved.rs) retains the bot’s earlier observations from the old checkpoint.
- The [protocol](protocol.ts) keeps the old opponent name for recordings and results. Use `levels` and `skillLabels` when offering a choice. The historical fourth entry in `difficulty` is for reading old records.

The [Rust server tests](rust/server/src/native/matches/bot/tests/saved.rs) check which decks a bot can inspect and which observations survive restarts and rewinds. The [solo difficulty selector](rust/server/src/native/rooms.rs) maps the old level 3 to Operator outside lessons.

## Historical evaluation

See the [retired experiment and results](https://github.com/PenguinToast/trace-seven/blob/f62e3665bed6cf7eb3da144effcc038eeb5ebdc0/game/ADAPTIVE.md#current-evaluation) for the original skill model and comparisons.
