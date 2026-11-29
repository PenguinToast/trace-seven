import type { Lesson } from './lessons.ts'
import { spotlight, stepsFor } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

export const corpFlatline: Lesson = {
  seed: 'line-457',
  decksOnly: true,
  steps: [
    corp(
      'Can you win with no points?',
      'Each point of damage trashes a random card from the Runner’s hand. More damage than cards means they flatline and you win. Keep this hand.',
      'keep',
    ),
    runner('keep'),
    corp(
      'First, track down the Runner',
      'You can deal 4 damage with End of the Line, but only if the Runner has a tag. A tag means you’ve tracked them down. Play Hedge Fund to pay for the attack.',
      'play', 'hedge_fund',
    ),
    corp(
      'Give them a reason to try HQ',
      'Guard your deck by installing Palisade on R&D. You want the Runner to try your hand, HQ.',
      'play', 'palisade', 'rd',
    ),
    corp(
      'Hide Ping in front of HQ',
      'Install Ping on HQ. The Runner can’t see what it does yet. If they run here, you can turn it on to give them a tag.',
      'play', 'ping', 'hq',
    ),
    spotlight('runnerHand', corp(
      'How many cards can they lose?',
      'The Runner’s hand, or grip, holds 5 cards. They’d survive 4 damage for now. Choose End turn and watch how many they play.',
      'end-turn',
    )),
    runner('play', 'sure_gamble'),
    runner('play', 'telework_contract'),
    runner('ability', 'telework_contract'),
    runner('run', undefined, 'hq'),
    spotlight('runnerHand', corp(
      'Their last click was a risk',
      'They’re down to 3 cards and can’t spend another click to draw or clear a tag. Rez Ping for 2 credits. It gives a tag as soon as it turns on.',
      'rez', 'ping',
    )),
    spotlight('tags', corp(
      'Your identity rewards you',
      'Reality Plus lets you draw 2 cards or gain 2 credits the first time each turn the Runner takes a tag. You have the card you need. Choose Gain 2 credits.',
      v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined,
    )),
    runner('continue'),
    runner('end-turn'),
    spotlight('tags', corp(
      'The tag outlasts the run',
      'Any Corp can trash a tagged Runner’s resource for 1 click and 2 credits. Try Trash on Telework Contract and confirm. They lose that income and keep the tag.',
      'trash-resource', 'telework_contract',
    )),
    spotlight('runnerHand', corp(
      'Deal more damage than they can take',
      'Exactly 3 damage would empty their hand and leave them alive. Play End of the Line. It costs 3 credits and removes 1 tag to deal 4 meat damage.',
      'play', 'end_of_the_line',
    )),
  ],
}
