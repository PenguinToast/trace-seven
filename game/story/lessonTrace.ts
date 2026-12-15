import type { Deck } from '../catalog.ts'
import type { Lesson } from './lessons.ts'
import { accept, access, approach, spotlight, stepsFor } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

// The campaign keeps its usual list. Here NBN trades one copy of End
// of the Line for a transaction that funds the Runner's first break.
export function traceOpponent(base: Deck): Deck {
  return {
    ...base,
    cards: { ...base.cards, end_of_the_line: base.cards.end_of_the_line - 1, vulture_fund: 1 },
  }
}

export const runnerTrace: Lesson = {
  seed: 'trace-38',
  opponent: traceOpponent,
  steps: [
    corp('keep'),
    runner(
      'This time you’re the Runner',
      'Keep this hand. Steal 2 points from guarded HQ and clear every tag before your turn ends.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'vulture_fund'),
    corp('play', 'palisade', 'rd'),
    corp('end-turn'),
    {
      ...spotlight('badPub', runner(
        'Which breaker works on Ping?',
        'Ping is a barrier. Find and install a matching breaker from your hand. The Corp’s bad publicity gives you 1 extra credit on each run.',
        'play', 'marjanah',
      )),
      practice: true,
      feedback: { carmen: 'Carmen breaks sentries. For a barrier, look for “Fracter” under the art.' },
    },
    spotlight('turn', runner(
      'Keep time to clear a tag',
      'Each tag costs 1 click and 2 credits to clear. Run HQ now to leave 2 clicks. The extra credit beside your balance expires when the run ends.',
      'run', undefined, 'hq',
    )),
    corp('rez', 'ping'),
    corp(v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined),
    spotlight('tags', runner(
      'The tag is already yours',
      'Ping gave you a tag when the Corp turned it on. Only “End the run” has a subroutine arrow. Marjanah can stop that line for 2 credits. The tag stays.',
      'dynamic-ability', 'marjanah',
    )),
    spotlight('turn', runner(
      'You still have 4 credits',
      'Bad publicity paid 1 of the 2 credits. You paid the other. Approach HQ to see a random card.',
      approach('hq'),
    )),
    runner(
      'What happens when you steal it?',
      'Steal Tomorrow’s Headline from HQ. It goes to your score area for 2 points. “Scored or stolen” means you also get a second tag.',
      access('tomorrows_headline', 'steal'),
    ),
    {
      ...spotlight('tags', runner(
        'Use your identity now?',
        'Once per turn, Zahya Sadeghi can pay you 1 credit per card accessed on a run on HQ or R&D. You saw one. Take the credit or pass. Can you clear both tags either way?',
        accept('zahya_sadeghi_versatile_smuggler'),
      )),
      practice: true,
      alternatives: a => a.answer === false,
    },
    spotlight('tags', runner(
      'Clear the first tag',
      'Ping gave you one tag and the agenda gave you another. Clearing both costs 2 clicks and 4 credits. Use −1 tag to clear the first.',
      'remove-tag',
    )),
    {
      ...runner(
        'One tag left',
        'You have 1 click left. What can you do to keep the Corp from playing End of the Line?',
        'remove-tag',
      ),
      practice: true,
    },
    spotlight('points', runner(
      'Safe from End of the Line',
      'You kept the 2 points. Running early gave you time to clear both tags before the Corp could act on them. Choose End turn to win.',
      'end-turn',
    )),
  ],
}
