import type { Lesson } from './lessons.ts'
import type { View } from '../types.ts'
import { access, approach, read, spotlight, stepsFor } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')
const titheLines = (v: View) => v.servers.find(s => s.id === 'archives')?.ice.find(f => f.uid === v.run?.ice)?.subs

// Both copies of Unity and Carmen are in the grip by the first discard.
// Any pair that leaves one of each leads to the same two-ice run.
export const runnerBreakers: Lesson = {
  seed: 'types-117606',
  steps: [
    corp('keep'),
    spotlight('hand', runner(
      'No more peeking',
      'Hands are private now. Tap the HQ count to see the card backs. Keep your hand, then get into HQ and Archives. You don’t need to find an agenda.',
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
    read({ card: 'cleaver', part: 'install' }, runner(
      'Fracters break barriers',
      'You’ve used Cleaver before. The word “Fracter” tells you it breaks barriers. Install it now.',
      'play', 'cleaver',
    )),
    runner(
      'Draw a card',
      'You can keep 5 cards at the end of your turn. Draw 1 now to give yourself more choices.',
      'draw',
    ),
    runner(
      'Draw 4 more cards',
      'VRcation makes you lose a click after you draw. Play it on your last click and you have none left to lose.',
      'play', 'vrcation',
    ),
    {
      ...runner(
        'Choose 2 cards to discard',
        'Keep a Carmen for sentries and a Unity for code gates. You have two of each. Which 2 cards can you spare?',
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
      'Choose Approach HQ. Reaching it makes the run successful. You access one random card. If a card flips, that’s the one.',
      approach('hq'),
    ),
    runner(
      'Can you spare 3 credits?',
      'Trashing this asset costs 3 credits. Save them for Carmen. Leave it in HQ, where it turns facedown when the breach ends.',
      access('regolith_mining_license', 'leave'),
    ),
    read({ card: 'carmen', part: 'type' }, runner(
      'Killers break sentries',
      'Carmen is a killer, so it can break sentries. Thanks to your run on HQ, you can install it for just 3 credits.',
      'play', 'carmen',
    )),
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
    {
      ...runner(
        'Which subroutines will you break?',
        'Tithe’s net damage costs you a random card. The other subroutine gives the Corp 1 credit. Neither ends the run. Let both fire or choose which to break for 1 credit each.',
        'dynamic-ability', 'carmen',
      ),
      practice: true,
      alternatives: a => a.kind === 'continue' || (a.id === 'carmen' && !!a.breakQuote),
      feedback: { cleaver: 'Cleaver breaks barriers. Tithe is a sentry. Look for a program that breaks sentry subroutines.' },
      explain: v => titheLines(v)?.some(s => s.broken) ? {
        title: 'One subroutine left',
        text: 'Spend 1 more credit to break the last subroutine, or let it fire.',
      } : undefined,
    },
    {
      ...runner(
        'You got past Tithe',
        'You spent 2 credits to keep your cards and deny the Corp a credit. Neither subroutine could end the run.',
        approach('archives'),
      ),
      explain: v => {
        const [damage, credit] = titheLines(v) ?? []
        if (damage?.fired) return { text: credit?.fired
          ? 'Net damage trashed a random card from your grip. Check the Heap to see which one. The Corp gained 1 credit. You kept all 3.'
          : 'Net damage trashed a random card from your grip. Check the Heap to see which one. The Corp gained nothing. You have 2 credits left.' }
        if (credit?.fired) return { text: 'You kept your cards and let the Corp gain 1 credit. You have 2 credits left.' }
      },
    },
    corp('rez', 'palisade'),
    {
      ...runner(
        'Which breaker fits?',
        'Palisade can end the run. Check its type. Which of your two icebreakers can stop it?',
        'dynamic-ability', 'cleaver',
      ),
      practice: true,
      feedback: { carmen: 'Carmen breaks sentries. Palisade is a barrier. Try your other breaker.' },
    },
    runner(
      'Two pieces of ice, one run',
      'You got past a sentry and a barrier on the same run. Approach Archives to finish the lesson.',
      approach('archives'),
    ),
  ],
}
