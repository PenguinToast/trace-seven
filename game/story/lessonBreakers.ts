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
      'Three tools in one hand',
      'To win, get into HQ and then Archives. You have a breaker for each of the three common ice types. Keep this hand.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'archives'),
    corp(v => v.actions.find(a => a.pickPurpose === 'replace' && a.mode === 'decline')),
    corp('credit'),
    corp('end-turn'),
    runner(
      'Two pieces of ice',
      'Both cards guarding Archives are facedown. You could meet two different types of ice on one run. Play Sure Gamble to fund your rig.',
      'play', 'sure_gamble',
    ),
    runner(
      'A fracter for barriers',
      'Cleaver says “Fracter” below the art. Its first ability breaks barrier subroutines. Install Cleaver. Now you can handle a barrier like Palisade.',
      'play', 'cleaver',
    ),
    runner(
      'A decoder for code gates',
      'Remember Whitespace? No amount of extra strength lets Cleaver break that code gate. Keep Unity, your decoder, in your grip. Draw 1 card.',
      'draw',
    ),
    read({ card: 'carmen', part: 'type' }, runner(
      'A killer for sentries',
      'Carmen is a killer. It can break sentries, which often deal damage. Play VRcation on your last click to draw 4 cards. You’ll have to choose what to keep.',
      'play', 'vrcation',
    )),
    {
      ...runner(
        'Which copies can you spare?',
        'You can keep 5 of 7 cards. You’ve drawn every killer (Carmen) and decoder (Unity). If both copies go to the heap, there’s no spare to draw. Keep one of each.',
        'end-turn',
      ),
      keep: ['unity', 'carmen'],
    },
    corp('credit'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    runner(
      'Get a discount on Carmen',
      'Carmen costs 5 credits, or 3 if you’ve already made a successful run this turn. Run the unguarded HQ first.',
      'run', undefined, 'hq',
    ),
    runner(
      'Reach HQ',
      'Choose Approach HQ. The run counts as successful even if you don’t find an agenda.',
      approach('hq'),
    ),
    runner(
      'Save your credits',
      'Trashing this asset would cost 3 credits. Choose Leave card so you can afford the run on Archives.',
      access('regolith_mining_license', 'leave'),
    ),
    runner(
      'Put your killer to work',
      'A breaker in your grip can’t help during an encounter. Install Carmen for 3 credits. You’ll have a killer and a fracter ready.',
      'play', 'carmen',
    ),
    runner(
      'Budget for the run',
      'Using a breaker can cost credits each time you meet ice. Gain 1 credit to bring 3 with you.',
      'credit',
    ),
    runner(
      'Try Archives',
      'Run Archives. You’ll meet the outermost ice first. Check its type as soon as the Corp rezzes it.',
      'run', undefined, 'archives',
    ),
    corp('rez', 'tithe'),
    read({ card: 'carmen', part: 'break' }, runner(
      'Tithe is a sentry',
      'Cleaver is stronger than Tithe but can’t break a sentry. Carmen can. Use Break all for 2 credits to avoid 1 net damage and deny the Corp 1 credit.',
      'dynamic-ability', 'carmen',
    )),
    runner(
      'One more piece of ice',
      'You kept a killer and saved a card from damage. Choose Approach next ice. Check the type again.',
      approach('archives'),
    ),
    corp('rez', 'palisade'),
    runner(
      'Switch to your fracter',
      'Palisade is a barrier. Use Cleaver to break “End the run” for your last credit.',
      'dynamic-ability', 'cleaver',
    ),
    runner(
      'Keep your options open',
      'Two breakers got you through. Unity is still in your grip for a future code gate. Before discarding, check your rig and stack for another copy. Approach Archives to win.',
      approach('archives'),
    ),
  ],
}
