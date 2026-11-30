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
      'This lesson starts with ice guarding HQ. Keep this hand. Steal 2 points from HQ and leave enough clicks to clear every tag before the turn ends.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'vulture_fund'),
    corp('play', 'palisade', 'rd'),
    corp('end-turn'),
    spotlight('badPub', runner(
      'Who pays for your run?',
      'Vulture Fund gave the Corp bad publicity. That gives you 1 extra credit on each run. Expect Ping at HQ again. It’s a barrier. Install Marjanah for free.',
      'play', 'marjanah',
    )),
    spotlight('turn', runner(
      'Keep time to clear a tag',
      'Each tag costs 1 click and 2 credits to clear. Run HQ now to leave 2 clicks. Look for +1 beside your credits. Spend it on this run or lose it.',
      'run', undefined, 'hq',
    )),
    corp('rez', 'ping'),
    corp(v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined),
    spotlight('tags', runner(
      'The tag is already yours',
      'Ping tagged you when the Corp rezzed it. Use Break all on Marjanah to cancel “End the run.” It’s the only subroutine. The tag stays.',
      'dynamic-ability', 'marjanah',
    )),
    spotlight('turn', runner(
      'You still have 4 credits',
      'The break cost 2. One came from bad publicity and one from your own credits. Choose Approach HQ to see a random card from the Corp’s hand.',
      approach('hq'),
    )),
    runner(
      'What happens when you steal it?',
      'You must steal Tomorrow’s Headline. Read “scored or stolen” on the card. Choose Steal to take 2 points and a second tag. You can afford to clear both.',
      access('tomorrows_headline', 'steal'),
    ),
    spotlight('tags', runner(
      'Take a credit as the run ends',
      'Your identity, Zahya Sadeghi, can pay you for cards you accessed. You saw one card in HQ. Choose Yes to gain 1 credit.',
      accept('zahya_sadeghi_versatile_smuggler'),
    )),
    spotlight('tags', runner(
      'Clear the first tag',
      'One tag came from Ping, the other from the agenda. Choose Remove a tag. You spend 1 click and 2 credits to clear just one.',
      'remove-tag',
    )),
    spotlight('tags', runner(
      'Even one tag is enough',
      'End of the Line could still cost you all 4 cards in your hand. Spend your last click and 2 credits to remove the other tag.',
      'remove-tag',
    )),
    spotlight('points', runner(
      'Safe from End of the Line',
      'You kept the 2 points. Running early gave you time to clear both tags before the Corp could act on them. Choose End turn to win.',
      'end-turn',
    )),
  ],
}
