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
      'Breach HQ, steal 2 agenda points and end that turn with no tags. A tag leaves you open to attacks from the Corp. Choose Keep hand.',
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
      'Watch your credits',
      'Select HQ to run. Look for +1 beside your 5 credits. If you don’t spend that extra credit during the run, it expires.',
      'run', undefined, 'hq',
    )),
    corp('rez', 'ping'),
    corp(v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined),
    spotlight('tags', runner(
      'Ping tagged you when it turned on',
      'The tag earned the Corp 2 credits through its identity card, Reality Plus. Use Break all to stop “End the run.” The tag stays because Ping gave it to you when it rezzed.',
      'dynamic-ability', 'marjanah',
    )),
    spotlight('turn', runner(
      'Check what the break cost',
      'Marjanah spent 2 credits. The extra credit from bad publicity paid for half the break, so you still have 4. Choose Approach HQ to access a random card.',
      approach('hq'),
    )),
    runner(
      'Read the agenda before you steal',
      'Steal Tomorrow’s Headline for 2 points. It gives you another tag, but you can afford to clear both.',
      access('tomorrows_headline', 'steal'),
    ),
    spotlight('tags', runner(
      'Two tags to remove',
      'You got one from Ping and one from the agenda. As the run ends, your identity, Zahya Sadeghi, can earn 1 credit for the card you accessed. Choose Yes.',
      accept('zahya_sadeghi_versatile_smuggler'),
    )),
    spotlight('tags', runner(
      'Spend a click to remove a tag',
      'Even one tag lets the Corp pay to trash your installed resources or play cards that hurt you. Choose Remove a tag for 1 click and 2 credits.',
      'remove-tag',
    )),
    spotlight('tags', runner(
      'One tag still puts you at risk',
      'You have 1 click and 3 credits left. Choose Remove a tag again. That clears your last tag and leaves 1 credit.',
      'remove-tag',
    )),
    spotlight('points', runner(
      'End your turn untagged',
      'You breached HQ, stole 2 agenda points and cleared both tags. Choose End turn to win this lesson.',
      'end-turn',
    )),
  ],
}
