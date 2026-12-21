# Adam paid a second click to check the same discard

In `multirun-proof-v1-bonus-iris-bonus-adam-0`, the [previous comparison](../sequences/README.md) noted that the Runner used an extra click to draw before attacking the remote. Replaying individual decisions shows what cost Adam the next turn's R&D visit. **Adam could have revealed the last facedown discard for free.** He returned to Archives on turn 12.

## What Adam knew

At decision 153 on turn 11, Always Be Running had already made Adam use his first click on a run. He was at Archives with three clicks, 14 credits and three cards, including Gordian Blade. Of 14 discards, one was facedown. Nine of the 25 unaccounted-for Corp cards were agendas. Their share of the pool is only a rough guide for a card the Corp chose to discard. No possible discard could cost Adam a card or a credit at access. Neutralize All Threats could compel a paid trash elsewhere, but these cards were already in Archives.

The Runner at `4cc86b8b4` gave this breach zero agenda value and stopped searching past it because of the unknown discard. Jacking out let the search continue to a twice-advanced remote where the estimated agenda chance exceeded 99.9%. Adam left, drew, installed Gordian Blade and stole Power Grid Reroute for three points.

## Isolating the cause

The following interventions use the [original seed and lists](../sequences/deals.jsonl.gz), the engine and Hard Corp at `e54f24719` and the Hard Runner at `4cc86b8b4`. Change only the named legal choice, then return control to the same Runner.

| Intervention | First run on turn 12 | Result |
|---|---|---|
| None | Archives | Corp 7–5 on turn 18 |
| Approach Archives at decision 153 | R&D | Runner 8–2 on turn 13 |
| Install Gordian Blade instead of drawing at decision 154 | Archives | Corp 7–5 on turn 18 |
| Run R&D at decision 175 | R&D | Runner 8–2 on turn 13 |

The earlier Runner broke both Enigma subroutines, took a credit with the spare click and drew at turn end with Safety First. The later Runner drew first and saved one credit by letting the click-loss subroutine fire on its last click. Both began turn 12 with two credits and the same three cards.

Approaching Archives revealed Foxtrot. Adam had accessed that physical card on turn 4 at R&D, but his view did not identify it as the facedown discard. He still drew before attacking the remote, but Archives fell from 3.95 to 0.40 on turn 12. R&D scored about 3.3 either way. Adam stole Oaktown Renovation there and won on turn 13 by stealing Project CAMB from HQ. Neither prize was known beforehand. The earlier Runner’s turn 12 and 13 views gave the sequence planner a 34% chance of finding an agenda at R&D and 54% at HQ with the extra access from Neutralize All Threats. Passing up a safe breach that preserved the entire remote attack was avoidable. The two later hits depended on the deal.

## Rechecking the revised planner

All 18 possible identities of the facedown discard leave the same money, grip and clicks for the remote. Five are agendas. Adam draws, spends 4 credits to install Gordian Blade, then pays 5 on Injunction, 2 on Dark Pool and 1 on Enigma. In all 18 projections he reaches the remote with 2 credits, 3 cards and no clicks left. Even the least favorable discard leaves the same projected score as jacking out (13.32). Adam continues on the tie.

With the original engine and Corp held fixed, using the revised Runner for just decision 153, from there until the end of turn 11 or for the whole game gave the same result. Adam attacked R&D on turn 12 and won 8–2 on turn 13.

As a separate decision check, replacing a faceup Hedge Fund with Shock! in the view and registered list makes Adam jack out. The net damage could trash Gordian Blade. With only that card in hand and 20 credits at the Corp, the damage would take the decoder for certain. Always Be Running could break only one of the two code gates' stopping subroutines. The planner continues in this tighter position if the discard is Hedge Fund again.

An already discarded asset can also satisfy Neutralize All Threats for free. An [engine comparison](../../tests/ai/accessResult.test.ts) checks a second run where this makes the difference between being forced to spend five credits trashing Private Contracts and keeping four to steal NAPD Contract.
