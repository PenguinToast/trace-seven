# One-turn puzzles

Choose **Puzzles** on the home screen. The library tracks five Runner and five Corp positions separately. Start anywhere. **Introductory**, **Intermediate** and **Advanced** describe the complexity of the interaction. The opponent uses Architect in every position.

## Playing a position

The board opens during your action phase with the listed clicks left. **Starting position** describes what you know at that moment, including relevant hidden cards. On a small screen, open **Intel & Hints** to read it. Hover over an underlined card name for its full image or select it for the rules.

You have until the end of this turn to meet the goal. There is no clock. Use the same board controls, breaker shortcuts, paid abilities and timing settings as in a regular match. You can still score or use an eligible paid ability after spending your last click. For a partial break, select the numbered subroutines and choose a source at the quoted price. To activate a breaker manually, inspect it with ⓘ or Shift-click.

- **Step back** takes back your last decision and any opponent response. **Rewind** lets you choose an earlier decision while the puzzle is in play.
- **Hints** offers two clues, one at a time. **Reveal solution** shows one tested line. Using help does not affect credit.
- **Restart** restores the starting board, including the card order and credits. You can restart or step back even after solving or missing the goal.
- **Review moves** replays the line you actually played. **Next puzzle** opens the next unsolved position.

Progress is private. Reopen an entry in Puzzles to resume your latest attempt. Once solved, it stays marked solved even if you rewind or try again. Restarting replaces the line available for review. Ordinary match history and campaign progress stay separate.

## Adding a position

Add a `Puzzle` to [Runner](puzzles/runner.ts) or [Corp](puzzles/corp.ts). Give it a unique, permanent ID. A saved attempt refers to that ID and reconstructs the starting board before replaying the player's decisions. Use a new ID for a changed position or goal and retain the old definition for recovery.

Specify the cards remaining in each zone. Both decks are ordered from the top. Ice is listed from innermost to outermost and defaults to rezzed. Corp root cards default to unrezzed. Specify starting counters explicitly. These are reduced inventories, so constructed deck size and ban lists do not apply. The server accepts only a published puzzle ID from the client.

[Placement and goals](engine/puzzle.ts) use the ordinary match engine after setup. Starting cards do not trigger install or score effects. The turn has already begun, including the Corp's mandatory draw. Steal and score targets count new events, optionally filtered by card or server. Points targets use the actual agenda threshold including modifiers. Flatline targets require a flatline. Ending the turn or winning a different way misses the goal.

Design around an interaction where order, costs or optional effects matter. Give players enough information to plan without guessing hidden cards. Include a brief explanation of the interaction for the solved board. Test the published line using [the puzzle test driver](tests/puzzles/play.ts), which selects legal decisions and lets Architect respond. Exercise plausible mistakes and alternative lines where they distinguish the goal. No solution script controls play.

The existing match store saves one board per player and puzzle, including the solve flag. Hosted match and recording limits apply. If you maintain your own Node filesystem allowlist, include read access to `game/puzzles/`.
