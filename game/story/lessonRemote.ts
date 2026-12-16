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
      'Steal 6 points before the Corp scores 6. Keep Sure Gamble for credits and Cleaver for barriers.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'new'),
    corp('play', 'nico_campaign', 'remote1'),
    corp('end-turn'),
    runner(
      'What’s behind that ice?',
      'Would you hide an agenda in a remote on your first turn? The Corp just built Server 1. Play Sure Gamble so you can afford to investigate.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Run before choosing a breaker',
      'Run Server 1. If the Corp wants this ice to stop you, they have to pay to rez it, turning it faceup.',
      'run',
      undefined,
      'remote1',
    ),
    corp('rez', 'palisade'),
    runner(
      'Let Palisade stop you',
      'Let the run end. You’re safe and still have 2 clicks.',
      'continue',
    ),
    runner(
      'What did that run buy you?',
      'For 1 click, you made the Corp spend 3 credits to rez a barrier. Install Cleaver for 3 credits.',
      'play',
      'cleaver',
    ),
    runner(
      'Back to Server 1',
      'Use your last click to run Server 1 again. Palisade is still rezzed. The Corp won’t have to pay again.',
      'run',
      undefined,
      'remote1',
    ),
    runner(
      'Why does this break cost 3?',
      'Palisade gains 2 strength on a remote. Choose Break all. Pay 2 credits to boost Cleaver from 3 to 4, then 1 to break.',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Look behind the ice',
      'Cleaver’s boost wears off. Approach Server 1 to see the card behind the ice, in the root.',
      'continue',
    ),
    corp('continue'),
    runner(
      'You found a source of income',
      'Trash Nico Campaign for 2 credits to deny the Corp 3 credits a turn for 3 turns.',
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
      'Urtica Cipher can have advancement counters too. With 1 counter, it deals 3 net damage when you access it, even with no tags. Install Telework Contract to fund another run.',
      'play',
      'telework_contract',
    ),
    spotlight('hand', runner(
      'Your next two clicks are up to you',
      'Take 3 credits from Telework Contract. With 2 cards in hand, 3 damage would end your game. Draw 1 before running Server 1, or try unguarded R&D.',
      'ability',
      'telework_contract',
    )),
  ],
}
