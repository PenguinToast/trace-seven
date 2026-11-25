# Workshop Proof

This small, original two-seat fixture exercises the platform while the game's production content is supplied separately. A pair of workshops submit samples across three beats. The highest final score wins. Equal scores are a draw.

## Setup and zones

Use the two lists in `decks.json` in their printed order, first element on top. Each workshop has a private hand, a concealed ordered deck, a one-card concealed submission slot and a public discard pile. The owner can see the face of its submission. The opponent sees whether the slot is filled. Both players see hand and deck counts, reserve, score, charged and screen flags, scheduled bonuses, current priority and beat. The workshops start with three reserve and zero score. Deal each the first two cards. Both can see their own hands. Sample deck order is for harness setup and omniscient playback only.

## Beat sequence

1. A takes the first turn on beats 1 and 3. B takes the first turn on beat 2. On its turn, a workshop may calibrate once, spending one reserve to gain a charge. It then submits one card from hand face-down. The other workshop takes its turn. There is no option to pass a submission.
2. When both have submitted, turn both samples face-up together. Resolve the lead workshop's sample completely, then the other one. A card may ask its owner to choose. Hold resolution until answered. Move both resolved samples to their public discard piles.
3. Resolve bonuses due this beat, in creation order. Clear all remaining charges and screens. After beats 1 and 2 each workshop draws its top card. Begin the next beat. After beat 3 discard future bonuses and compare final scores. Scores cannot be negative.

## Fixture rulings

- A charge adds one to its owner's next positive score gain **from its submitted card** this beat. Consume it even if a screen reduces that gain. A screen reduces the opposing workshop's next positive gain by one, to a minimum of zero, and is then consumed. Apply charge first, screen second. Bonuses due at beat end can consume an opposing screen. A charge never increases a scheduled bonus.
- A screen only applies to later gains. A saved bonus falls due even if the workshop plays a different sample next beat. In beat 3 a new next-beat bonus cannot score before the match ends.
- Narrow Hem awards its base point before the payment decision. At one or more reserve, prompt its owner to spend one for two more points or decline. At zero reserve, skip the prompt. Resolve the base point and the optional two as separate gains.
- Slip Gauge reveals the next deck face only to its owner. That face remains identifiable until drawn. Drawing it is a new hand membership, but the owner already knows the card's identity. In these lists, every required deal and lookup succeeds.
- Keeping a reserve threshold and being behind are evaluated during the card's resolution. A tie does not count as being behind. Reserve has no cap.
- Undo a calibration as a separate voluntary action before submitting. Restore reserve, charge and turn, and create a new branch. An opponent's discretionary action or a disclosure of new secret information closes earlier undo checkpoints. A simultaneous reveal closes checkpoints for both submissions. A later private peek closes earlier checkpoints for both seats, with a generic public reason. Fixture traces assert these cases. New reversible actions after a barrier remain eligible.
- Show a submission face only on the submitting seat's timeline until both cards turn over. The omniscient postgame timeline may see both decks, hands and submissions at every point. Rewinding the playhead to an earlier frame restores its visibility. Abandoned calibration branches remain in the authority's history.

For a local check, run `node fixtures/verify.mjs` from the package root. The checker is a reference reader for these finite vectors. The production engine should reproduce them from its own commands and events.
