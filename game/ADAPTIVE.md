# Retired Adaptive difficulty

[Skirmish and campaign opponents](AI.md) use Easy, Medium or Hard. An older Adaptive setting opens on **Medium**. The bot no longer estimates player skill or changes difficulty between turns. Only Hard Skirmish receives the opposing starting decklist.

## Existing games

- [Loading a resumable solo match](server/model.ts) converts the old level to Medium and drops obsolete skill estimates. The opponent becomes Operator. Expired and completed matches keep their original result.
- A rematch starts at Medium. Rewinding a completed Adaptive game to a playable position resumes on Medium. [Rewind recovery](server/matchStore.ts) retains the bot’s earlier observations from the old checkpoint.
- The [protocol](protocol.ts) keeps the old opponent name for recordings and results. Use `levels` and `skillLabels` when offering a choice. The historical fourth entry in `difficulty` is for reading old records.

The [server tests](tests/server/botMemory.test.ts) cover decklist visibility, rematches, rewinds and saved observations. [Solo network tests](tests/server/networkSolo.test.ts) exercise an older client’s level selection.

## Historical evaluation

See the [retired experiment and results](https://github.com/PenguinToast/trace-seven/blob/11c045eef836ec4e8db4e7fd97fc89ebd10143de/game/ADAPTIVE.md#current-evaluation) for the original skill model and comparisons.
