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
      'Get in and cover your tracks',
      'You’re the Runner now. Can you steal 2 points from HQ and end the turn untagged? Each tag takes 1 click and 2 credits to clear. Keep this hand.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'vulture_fund'),
    corp('play', 'palisade', 'rd'),
    corp('end-turn'),
    spotlight('badPub', runner(
      'The Corp’s bad publicity helps you',
      'Vulture Fund made the Corp money but gave it 1 point of bad publicity. That gives you 1 extra credit on every run. Install Marjanah for 1 click and no credits.',
      'play', 'marjanah',
    )),
    spotlight('turn', runner(
      'Leave time to escape',
      'Run HQ now and you’ll have 2 clicks left to clear tags. Watch for +1 beside your 5 credits. That extra credit lasts only for this run.',
      'run', undefined, 'hq',
    )),
    corp('rez', 'ping'),
    corp(v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined),
    spotlight('tags', runner(
      'Ping tagged you when it turned on',
      'Your first tag this turn triggered the Corp’s identity, Reality Plus. The Corp took 2 credits. Use Break all to stop “End the run.” Breaking won’t undo the tag.',
      'dynamic-ability', 'marjanah',
    )),
    spotlight('turn', runner(
      'Check what the break cost',
      'Marjanah spent 2 credits. The extra credit from bad publicity paid for half the break, so you still have 4. Choose Approach HQ to access a random card.',
      approach('hq'),
    )),
    runner(
      'Read the agenda before you steal',
      'Steal Tomorrow’s Headline for 2 points and a second tag. You saved 2 clicks and 4 credits to clear both.',
      access('tomorrows_headline', 'steal'),
    ),
    spotlight('tags', runner(
      'Two tags to remove',
      'You got one from Ping and one from the agenda. As the run ends, your identity, Zahya Sadeghi, can earn 1 credit for the card you accessed. Choose Yes.',
      accept('zahya_sadeghi_versatile_smuggler'),
    )),
    spotlight('tags', runner(
      'Spend a click to remove a tag',
      'You still have 2 clicks because you ran early. Choose Remove a tag. Watch the tag count fall by 1 as you spend 1 click and 2 credits.',
      'remove-tag',
    )),
    spotlight('tags', runner(
      'One tag still puts you at risk',
      'With 1 tag left, the Corp could play End of the Line. You’d survive its 4 damage but lose all 4 cards in your grip. Remove the last tag.',
      'remove-tag',
    )),
    spotlight('points', runner(
      'End your turn untagged',
      'You breached HQ, stole 2 agenda points and cleared both tags. Choose End turn to win this lesson.',
      'end-turn',
    )),
  ],
}
