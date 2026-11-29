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
      'Which cards are worth keeping?',
      'Get into HQ, then Archives, to win this lesson. Keep this hand. It has a way past each of the three most common types of ice.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'archives'),
    corp(v => v.actions.find(a => a.pickPurpose === 'replace' && a.mode === 'decline')),
    corp('credit'),
    corp('end-turn'),
    runner(
      'Two unknowns at Archives',
      'Each facedown piece of ice might call for a different breaker. Play Sure Gamble so you can afford to install more than one.',
      'play', 'sure_gamble',
    ),
    runner(
      'Fracters break barriers',
      'Look under the art on Cleaver. “Fracter” means it can break the subroutines on barriers like Palisade. Install Cleaver.',
      'play', 'cleaver',
    ),
    runner(
      'Decoders break code gates',
      'Cleaver can’t break Whitespace, however strong it gets. That code gate calls for a decoder like Unity. Keep Unity in hand and draw 1 card.',
      'draw',
    ),
    read({ card: 'carmen', part: 'type' }, runner(
      'Killers break sentries',
      'Save Carmen for a sentry. Use your last click on VRcation to draw 4 cards. Its penalty is to lose a click, but you’ll have none left to lose.',
      'play', 'vrcation',
    )),
    {
      ...runner(
        'Choose 2 cards to discard',
        'Your hand limit is 5. Keep a Carmen and a Unity. Your deck has no more copies. Mark 2 cards to send to your heap, then choose Discard & end turn.',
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
      'You could pay 3 credits to trash this asset. You’ll need that money for Carmen. Choose Leave in HQ.',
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
      'Carmen’s strength is 2. Tithe’s is 1. Use Break all for 2 credits. You avoid losing a random card to damage and stop the Corp from gaining 1 credit.',
      'dynamic-ability', 'carmen',
    )),
    runner(
      'Was it worth breaking both?',
      'Neither line on Tithe ends the run. Next time, you could select just the damage line to break and save 1 credit. Choose Approach next ice.',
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
      'You used two breakers and still have Unity for a code gate. Before discarding a breaker, check your rig and deck for another. Approach Archives to win.',
      approach('archives'),
    ),
  ],
}
