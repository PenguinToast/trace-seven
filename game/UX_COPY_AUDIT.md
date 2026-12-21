# Interface copy and controls

Read the screen with the controls and status labels visible. Cut any sentence that repeats them. Keep information that changes a player's decision beside that decision. Put optional explanations in a disclosure, a help button or the Field Guide.

## What stays in view

| Where | What matters |
| --- | --- |
| Home and account | Say when guest games expire, which saves will open and what a recovery or sync choice does to progress and credentials. |
| Deck selection and Skirmish | Keep legality errors beside the choice. Offer the identity ability and game plan on request. Use counts and example cards for decks without a written plan. |
| Room setup and readiness | Show who can join, watch, see hidden information or see live pointers. Explain consent and revocation for full information. Put open decklists and automatic replay sharing beside **Ready**. Use the disclosure to explain the consequences of sharing and where to change the default. |
| Lobby, room and match chat | Identify the audience, retention and connection state where relevant. Say when spectators can read or join the conversation. |
| Formats, timing and rewind | Lead with the differences and available choices. Put detailed timing rules under **How timing works**. State rewind limits, approval requirements and consequences. |
| Lessons, campaign, puzzles and Heist | Preserve teaching steps, mission conditions, requested hints and the consequences of failing or abandoning a run. These can differ from the standard rules. |
| In-game choices, results and replays | Keep prices, timing exceptions, effects on hidden information and warnings about irreversible sharing or lost progress. Make the reason for an unavailable move inspectable. |

## Reuse the controls

- Use [SettingsHelp](ui/SettingsHelp.tsx) for a setting. Connect the control's `aria-describedby` to the matching `<id>-note`. For a value with more detail, [Readout](ui/table/Readout.tsx) handles focus, hover, touch and placement inside dialogs and split screens. Keep the main action usable on the first tap.
- For adjacent choices, [ChoiceGroup](ui/ChoiceGroup.tsx) follows the selected button or radio and respects reduced motion. Give the active item `aria-pressed`, `aria-current` or a checked input. Pass the selected value to the group.
- For a rule or payment restriction, use [UnavailableButton](ui/cards/Unavailable.tsx) for a card ability or [DisabledButton](ui/DisabledButton.tsx) elsewhere. Give it the usual label and the localized reason from the same legality check. Keep it free of command handlers and hidden card details.
- Use [pending](ui/disabled.ts) during a request and `visibleLimit` for a limit already explained on screen. For example, the current and maximum counts can explain why a player can’t add another copy. Use `NativeControl` when forwarding disabled state. The [disabled control check](tests/checkDisabled.ts) runs in `npm run check`.

## Review a change

Follow the [translation and card naming guidance](TERMINOLOGY.md#choosing-text-and-card-names) for visible text, tooltips, icon buttons, accessible names and changing values such as a divider percentage. Switch language while the control is active. Confirm that its accessible name, current value and reason match what a player can see.

Use the [responsive checks](CHECKS.md#responsive-ui-checks). Exercise keyboard, pointer and touch paths, including dismissal and reopening. Check that help stays reachable without covering the decision, compact controls keep their meaning and a blocked action cannot fire.
