# Interface copy review

December 8, 2026

We reviewed the English text in the player interface, looking for repeated instructions, account mechanics and explanations that precede a routine action. The review included a scan of longer strings in the view components, a check of shorter labels around them and a separate pass over prompts and errors outside those components. Card rules, story scripts and the in-game identity summaries were outside the rewrite.

## What stays in view

| Where | Decision |
| --- | --- |
| Home and sign-in | Home explains when guest games expire. Sign-in explains which saves will open. Account creation, recovery and sync conflicts still explain what happens to progress or credentials. |
| Deck selection and Skirmish | Let players scan decks and choose one directly. Show the identity ability and game plan on request. For decks without a written plan, use counts and example cards. Keep legal-deck errors beside the choice. |
| Room creation | Show who can see the room name and identities. Explain spectator access when viewers are enabled. Keep the warning about hidden cards and mutual consent. |
| Waiting room | Show readiness, access settings and any open-list disclosure. Remove the seat explanation and repeated invite instructions. Show the replay-sharing preference beside **Ready**. Expand it for the privacy implications and where to change it. |
| Lobby and room chat | Keep the audience, retention and connection state. Remove suggestions for what to say in an empty chat. |
| Formats, timing and rewind | Lead with format differences and controls. Put the timing rules under **How timing works**. Keep rewind limits and consequences, including opponent approval. |
| Lessons, campaign, puzzles and Heist | Keep teaching steps, mission conditions, hints requested by the player and consequences of failing or abandoning a run. These can differ from the standard rules. |
| In-game choices, results and replays | Keep prices, timing exceptions, effects on hidden information, reasons a move is unavailable, and warnings about irreversible sharing or lost progress. Keep detailed card, resource and shortcut help available on demand. |

For future changes, check the screen with its buttons and status labels visible. If the sentence just repeats one of them, cut it. If it changes a player's decision, put it beside that decision. Keep optional background in a disclosure or the guide.

See the [responsive checks](CHECKS.md#responsive-ui-checks) for browser coverage.
