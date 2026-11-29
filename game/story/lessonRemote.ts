import type { Lesson } from './lessons.ts'
import { stepsFor, access, spotlight } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

// Two runs on the same remote. The first reveals the ice. The second
// denies three payouts. The player decides what to do about the next install.
export const runnerGame: Lesson = {
  seed: 'remote-3937',
  steps: [
    corp('keep'),
    spotlight('points', runner(
      'Now play the other side',
      'Steal 6 points before the Corp scores 6. You can redraw once. Keep this hand for Sure Gamble to earn credits and Cleaver to break barriers.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'new'),
    corp('play', 'nico_campaign', 'remote1'),
    corp('end-turn'),
    runner(
      'What’s behind that ice?',
      'Last game you hid an agenda in a remote server. The Corp just built Server 1. Play Sure Gamble so you can afford to investigate.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Run before choosing a breaker',
      'Run Server 1. If the Corp wants this ice to stop you, they have to pay to turn it on and show you what it does.',
      'run',
      undefined,
      'remote1',
    ),
    corp('rez', 'palisade'),
    runner(
      'Let Palisade stop you',
      'Read its only line. It ends the run without hurting you. Choose Let Palisade end the run. You’ll still have 2 clicks.',
      'continue',
    ),
    runner(
      'What did that run buy you?',
      'For 1 click, you made the Corp spend 3 credits and reveal a barrier. Install Cleaver for 3 credits.',
      'play',
      'cleaver',
    ),
    runner(
      'Back to Server 1',
      'Use your last click to run Server 1 again. Palisade is still on. The Corp won’t have to pay again.',
      'run',
      undefined,
      'remote1',
    ),
    runner(
      'Why does this break cost 3?',
      'Palisade gets 2 extra strength on a remote. Use Break all. You pay 2 credits to raise Cleaver from 3 to 4 strength, then 1 to break the subroutine.',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Look behind the ice',
      'Cleaver’s boost wears off as you pass. Choose Approach Server 1. You’ll see the card in its root, the space behind the ice.',
      'continue',
    ),
    corp('continue'),
    runner(
      'You found a source of income',
      'If the Corp rezzes Nico Campaign, it can collect 3 credits a turn for 3 turns. Choose Trash. For 2 credits you send it to Archives before the first payout.',
      access('nico_campaign', 'trash'),
    ),
    runner(
      'Watch the empty space',
      'End your turn. Palisade still guards Server 1. The Corp can hide a new card here and start adding counters. Will you run again?',
      'end-turn',
    ),
    corp('play', 'whitespace', 'hq'),
    corp('play', 'offworld_office', 'remote1'),
    corp('advance', 'offworld_office'),
    corp('end-turn'),
    runner(
      'An agenda or a trap?',
      'Urtica Cipher can take counters too. With 1 counter, it deals 3 damage when you access it, even with no tags. Install Telework Contract to fund another run.',
      'play',
      'telework_contract',
    ),
    spotlight('hand', runner(
      'Your next two clicks are up to you',
      'Take 3 credits from Telework Contract. With 2 cards, 3 damage would kill you. Draw 1 before risking Server 1, or try unguarded R&D. Play to 6. Hint can help.',
      'ability',
      'telework_contract',
    )),
  ],
}
