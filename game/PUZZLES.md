# One-turn puzzles

Choose **Puzzles** on the home screen. There are 22 Runner and 22 Corp positions. Start anywhere. Architect plays the other side. All 44 puzzles use a single turn, with as many retries as you like.

## Choosing a challenge

- **Daily three** changes at midnight UTC. Start with an Introductory puzzle, switch sides for an Intermediate one, then take on an Advanced or Expert finish. Play them in any order. **Next daily puzzle** takes you to one you still need today.
- A daily pick uses the same board as its library entry. Solving it from either place counts that day. If you finished it on a previous day, **Restart** to try again for today's check mark. Your library credit stays. When the date changes, you can finish any open board at your own pace.
- Search by puzzle title, goal or a card in the position. Combine a side, difficulty, goal and progress to narrow the list. **Surprise me** picks from that list, giving unsolved puzzles priority. **Clear filters** restores the whole library.
- Return to the library to pick up where you left off, even after rotating the screen. If solving a puzzle removes it from the list, the next puzzle takes its place. At the end of the list, you’ll return to the last match or **Clear filters** if none remain.
- Six positions ask you to **trash installed cards**. Look for a named target or a number to remove. Only opposing cards that you trash while they are installed count. Trashing a copy from R&D, paying a cost with your own card or losing a card to the game rules won't help.

| Difficulty | Runner | Corp | Total |
| --- | ---: | ---: | ---: |
| Introductory | 5 | 4 | 9 |
| Intermediate | 6 | 6 | 12 |
| Advanced | 4 | 7 | 11 |
| Expert | 7 | 5 | 12 |

## Playing a position

The board opens during your action phase with the listed clicks left. **Starting position** describes what you know at that moment, including relevant hidden cards. On a small screen, open **Intel & Hints** to read it. Hover over an underlined card name for its full image or select it for the rules.

You have until the end of this turn to meet the goal. There is no clock. Use the same board controls, breaker shortcuts, paid abilities and timing settings as in a regular match. You can still score or use an eligible paid ability after spending your last click. For a partial break, select the numbered subroutines and choose a source at the quoted price. To activate a breaker manually, inspect it with ⓘ or Shift-click.

- **Step back** takes back your last decision and any opponent response. **Rewind** lets you choose an earlier decision while the puzzle is in play.
- **Hints** offers two clues, then one solution step at a time. **Reveal solution** shows the whole line. Closing the dialog keeps your place while you play.
- **Watch solution** plays a winning line from the opening position on a separate board. Pause, change speed, step forward or back, scrub, or open the move list. **Back to puzzle** returns to your own attempt. Help is free. Watching a solution never awards a solve.
- **Restart** restores the starting board, including the card order and credits. You can restart or step back even after solving or missing the goal.
- **Review moves** replays the line you actually played. **Next puzzle** opens another unsolved position matching your library filters. Return to **All puzzles** to change the selection.

Progress is private. Reopen an entry in Puzzles to resume your latest attempt. Once solved, it stays marked solved even if you rewind or try again. Restarting replaces the line available for review. Guest attempts and solve credit expire 30 days after the last move in that game. Ordinary match history and campaign progress stay separate.

## Expert positions

Choose **Expert** in the difficulty filter. Any line that reaches the goal counts.

| Side | Position | Challenge |
| --- | --- | --- |
| Runner | Wet Paint | Start with two clicks and steal three agendas from three protected servers. |
| Runner | Service Entrance | Steal from each central against a blockade on HQ and an access limit on R&D. |
| Runner | Scar Tissue | Survive core damage and pay for four steals on a single run. |
| Runner | Leapfrog | Get past three pieces of ice and reach the fourth card in R&D. |
| Runner | Some Assembly Required | Take two agendas from R&D and another from Server 1. |
| Runner | The Fourth Key | Steal an agenda from each of four servers. |
| Runner | Controlled Burn | Trash five installed Corp cards with two clicks. |
| Corp | Closing Bell | Start with one card in HQ and put seven points in the score area. |
| Corp | Geometric Series | Start with one credit and flatline a Runner with seven cards in grip. |
| Corp | Perfect Pitch | Flatline Zahya through a five-card grip. |
| Corp | Grand Opening | Turn one credit and an empty score area into seven points. |
| Corp | Open Pit | Start broke and trash all four cards in the Runner's rig. |

## Adding a position

Add a `Puzzle` to a [registered set](puzzles/index.ts). See the [Runner](puzzles/runnerExpansion.ts), [Corp](puzzles/corpExpansion.ts) and [trash](puzzles/specialOps.ts) examples. Give it a unique, permanent ID. A saved attempt refers to that ID and reconstructs the starting board before replaying the player's decisions. Use a new ID for a changed position or goal and retain the old definition for recovery.

Specify the cards remaining in each zone. Both decks are ordered from the top. Ice is listed from innermost to outermost and defaults to rezzed. Corp root cards default to unrezzed. Specify starting counters explicitly. These are reduced inventories, so constructed deck size and ban lists do not apply. The server accepts only a published puzzle ID from the client.

Starting a card rezzed reveals it to the Runner until it is derezzed. Each piece has a single orientation. A rezzed card becomes facedown on derez. An agenda can instead start faceup if its rules require it. The [solution checks](tests/server/puzzleSolution.test.ts) inspect the Runner’s view at every step for unrezzed ice, assets and upgrades that should be hidden. A remembered printing can still be inspected from the card back.

[Placement and goals](engine/puzzle.ts) use the ordinary match engine after setup. Starting cards do not trigger install or score effects. The turn has already begun, including the Corp's mandatory draw. Steal and score targets count new events, optionally filtered by card or server. Points targets use the actual agenda threshold including modifiers. Flatline targets require a flatline. Ending the turn or winning a different way misses the goal.

Design around an interaction where order, costs or optional effects matter. Give players enough information to plan without guessing hidden cards. Write two hints, a sequence of solution steps and a short explanation for the solved board. Test the published line using [the puzzle test driver](tests/puzzles/play.ts), which selects legal decisions and lets Architect respond. Exercise plausible mistakes and alternative lines where they distinguish the goal.

Add the player's decision captions to [solution moves](puzzles/solutionMoves.ts). A pair of caption and one-based index selects a particular copy among identical options. The [demonstration](server/puzzleSolution.ts) starts a separate game, chooses legal actions by caption and lets Architect respond. It caches only the solving seat's view. The [solution test](tests/server/puzzleSolution.test.ts) checks every line against the current engine and runs in CI against the packaged server. Rerun it after changing decision labels or AI behavior.

The match store saves one board per player and puzzle, including the solve flag and latest solve time. A solve without a timestamp still counts in the library. Hosted match and recording limits apply. If you maintain your own Node filesystem allowlist, include read access to `game/puzzles/`.
