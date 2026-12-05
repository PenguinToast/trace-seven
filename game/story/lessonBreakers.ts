import type { Lesson } from './lessons.ts'
import { access, approach, read, spotlight, stepsFor } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

// Both copies of Unity and Carmen are in the grip by the first discard.
// Any pair that leaves one of each leads to the same two-ice run.
export const runnerBreakers: Lesson = {
  seed: 'types-117606',
  steps: [
    corp('keep'),
    spotlight('hand', runner(
      'No more peeking',
      'Hands are private now. Keep this hand for all three types of breakers. Run HQ, then Archives. Ice already guards Archives.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'archives'),
    corp(v => v.actions.find(a => a.pickPurpose === 'replace' && a.mode === 'decline')),
    corp('credit'),
    corp('end-turn'),
    read({ card: 'sure_gamble', part: 'cost' }, runner(
      'Two unknowns at Archives',
      'Archives has two pieces of ice now. Fund your breakers with Sure Gamble, a one-use event.',
      'play', 'sure_gamble',
    )),
    runner(
      'Fracters break barriers',
      'Look under the art on Cleaver. “Fracter” means it can break the subroutines on barriers like Palisade. Install Cleaver.',
      'play', 'cleaver',
    ),
    runner(
      'Decoders break code gates',
      'Save Unity for code gates like Whitespace. Cleaver can’t break them. Draw 1 for more options.',
      'draw',
    ),
    read({ card: 'carmen', part: 'type' }, runner(
      'Killers break sentries',
      'Keep Carmen. Play VRcation on your last click to draw 4 cards. You’ll have no click left to lose.',
      'play', 'vrcation',
    )),
    {
      ...runner(
        'Choose 2 cards to discard',
        'Save one Carmen and one Unity. You have no more in your deck. Discard 2 cards to your heap to end the turn.',
        'end-turn',
      ),
      keep: ['unity', 'carmen'],
    },
    corp('credit'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    runner(
      'Run before you install',
      'A successful run this turn cuts Carmen’s install cost from 5 credits to 3. Run HQ first. There’s no ice in the way.',
      'run', undefined, 'hq',
    ),
    runner(
      'What makes a run successful?',
      'Choose Approach HQ. Reaching the server counts even if you don’t find an agenda.',
      approach('hq'),
    ),
    runner(
      'Can you spare 3 credits?',
      'Trashing this asset costs 3 credits. Save them for Carmen and leave it in HQ.',
      access('regolith_mining_license', 'leave'),
    ),
    runner(
      'Install Carmen',
      'The discount lasts for the rest of this turn. Install Carmen for 3 credits now so you can use it on the next run.',
      'play', 'carmen',
    ),
    runner(
      'Budget for both pieces of ice',
      'Installing a breaker is only the first cost. Using it can cost more. Gain 1 credit to bring 3 on the run.',
      'credit',
    ),
    runner(
      'Check the outer ice first',
      'Run Archives. When the Corp turns the first ice faceup, check its type. Which of your installed breakers can handle it?',
      'run', undefined, 'archives',
    ),
    corp('rez', 'tithe'),
    read({ card: 'carmen', part: 'break' }, runner(
      'Sentry · Carmen',
      'Tithe’s damage trashes a random card. Use Break all for 2 credits to stop both lines.',
      'dynamic-ability', 'carmen',
    )),
    runner(
      'Was it worth breaking both?',
      'Neither line ends the run. Breaking only the damage line saves 1 credit. Approach the next ice.',
      approach('archives'),
    ),
    corp('rez', 'palisade'),
    runner(
      'Barrier · Cleaver',
      'This time the line says “End the run.” Cleaver has enough strength. Use Break all for your last credit to get past Palisade.',
      'dynamic-ability', 'cleaver',
    ),
    runner(
      'Keep a way past each type',
      'You still have Unity for code gates. Check for spare breakers before discarding. Approach Archives to win.',
      approach('archives'),
    ),
  ],
}
