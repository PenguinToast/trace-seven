# Automatic credit effects

Makler spends 2 credits to break Palisade and earns 1 back on its first full break of the turn. The match log shows the cost and refund separately, so you can check both even if you miss the animation. Bukhgalter can even pay 2 credits to break Tithe and gain both back without moving the balance.

## Recording the result

Use the normal `gain` or `gainFrom` engine helpers for card effects. The ledger records the amount that actually changed, including losses limited by available credits. The same path handles credit modifiers such as GameNET. A public card source produces one match log entry with the recipient, amount and inspectable name. Avoid adding a separate log line in the card definition.

Use `g.withdraw` for payouts from a card. It links the decrease on the card and the increase in the pool to the same entry. If a combined reward already announces the gain, pass its public log reference to `g.gain` along with the source. The reference holds the position for each viewer, so an intervening private line cannot shift the link. Replays keep the existing per-viewer positions.

An installed, public source gets an optional `ResourceChange.sourceUid` for payouts and withdrawals. The engine captures the slot and visibility when the ability starts so a zone change cannot identify a new hidden copy. A payment's `bankUid` still identifies the account that funded it. Older replays without a source slot retain their receipts and never guess the copy from the title.

## What players see

- A visible card shows its name and gain, then a short trail to the recipient's credit pool. A hosted source can use its host tab. If the card is offscreen or covered, the player's reminder strip can carry the receipt.
- Simultaneous sources share a brief total. The match log keeps individual costs and gains in order. Multiple copies of Rezeki and Nico Campaign keep separate receipts.
- Transfers from cards such as Daily Casts and Telework Contract already show counter changes. Subroutines have their cascade and identities have their own animation. Those effects keep a single visual explanation.
- The cue waits for automatic board scrolling, leaves controls live and clears on input or a timeline change. The log and itemized amounts remain available with motion disabled.

## Verification

`tests/engine/resourceChanges.test.ts` covers public and private sources, losses, GameNET, Valentina and a final withdrawal. `tests/ui/changeSummary.test.ts` checks full breaks from a second copy, a zero-net outcome and multiple turn-start payments. `tests/engine/playDestinations.test.ts` covers the gain from Petty Cash played from either HQ or Archives.

For a manual check, run HQ with Makler facing Palisade and choose **Fully break**. Watch from both seats. The break should lead into **Makler +1₡**, the match log should show the 2-credit payment separately and the next run choice should already respond. Repeat with Bukhgalter against Karunā on a narrow phone, where the encounter panel closes and the board can scroll.
