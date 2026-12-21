# Does the live build make the same run decisions?

The AI served by the local game matched the source on **701 of 701 decisions**. We added 229 decisions to check [two fixes for stalled matches](#endless-runs) made after the win-rate comparisons. The original 472 still match the frozen source used for the second match comparison.

## Access decisions

The original sample includes 53 plans with two or more visits. For example, the Hard Runner continued on R&D when it could still afford a second steal, and left Archives when a compulsory trash would consume the money for that steal.

| Input | Decisions | Plans with 2+ visits |
|---|---:|---:|
| [Paired accesses](../../tests/ai/accessPairs.test.ts) | 119 | 33 |
| [Tagged access](../../tests/ai/taggedAccess.test.ts) | 6 | 0 |
| [Consecutive runs](../../tests/ai/runSequence.test.ts) | 107 | 20 |
| Hard Reboot Skirmish, both seats | 240 | 0 |

We repeated the [first comparison](../access-pairs/service.md#how-we-compared-decisions) with the added Archives and R&D test and the same match seed. We passed each seat’s view, prior memory, opponent list and variation roll to the source and the compiled AI. In Chromium 149.0.7827.55 the module served on port 4310 returned the same actions, scores, plans, reasons, memory and hints as both source versions in Node 25.6.1. Bun 1.4.4 differed in one hint score by 1.78 × 10⁻¹⁵, with the same suggested move. These results cover the sampled inputs. The [match comparison](README.md) measures playing strength separately.

## Hosted install recording

We repeated the [longer hosted-install replay](../access-pairs/service.md#hosted-corp-installs--december-20-2026) that previously timed out in Chromium at 600×600. With 12 servers on the board at decision 124, the install, replay caption, host highlight, navigation, perspective changes and full log all worked in English and German. This retry used browser emulation on a disposable server.

## Endless runs

An additional match exposed a stall. Ice could repeatedly send the Runner back to the start of a run while the Runner gained credits and the Corp recovered the entire rez cost. We tested the separate fix in seven [run scenarios](../../tests/ai/optionalVisits.test.ts). The Runner could still drain the Corp’s credits or earn enough to break the ice. When neither was possible, the Runner jacked out or, if that was prohibited, the Corp eventually declined to rez.

A second stall happened during access. Ganked! forced an encounter with Drafter, which recovered and reinstalled Ganked! In the test we made the Runner access the upgrade before Project Atlas. The Corp stopped after two encounters and the Runner stole Atlas. With a damaging subroutine from Project Kusanagi, the Corp continued and flatlined the Runner on the fifth encounter.

The first seven scenarios added 99 Runner and 72 Corp decisions. The two Ganked! scenarios added 22 Runner and 36 Corp decisions. After each fix we repeated the earlier tests. Their inputs and results were unchanged. The served module in Chromium, Node and Bun agreed on all 229 additional decisions, memory updates and hints.

## Local build · December 20, 2026

We rebuilt the game with the verified media manifest and restarted it on port 4310. The WebSocket greeting, build manifest and source reported the same engine version. The greeting included **Ice during access**. The health check returned `ok`. The home page had the expected build ID. The game script, stylesheet, AI module and all 12 language packs matched the built files byte for byte at their hashed URLs.

- Frozen engine for the win-rate comparison `last-address/4-622d3235e99f70f5b129e9b5d75a9855`
- Served engine `last-address/4-83e52e7fea86afd4ed7be63bb4f46539`
- Browser build `f5ac56cc67a932d6a695825182ec5a137bfd49b9fdd62f8d7ecce06bfa293a62`
- AI module SHA-256 `f7b88d72dfd263f2b4532221d768eba0818fe06788d1754f877bbb022dd2e8fa`

The emitted AI module grew from 281,165 to 282,352 bytes since the hosted-install build, including 208 bytes for the two stall fixes. We compressed each file separately with Node’s gzip at level 9. This excludes shared dependencies.
