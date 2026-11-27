import type { Lesson } from './lessons.ts'
import { spotlight, stepsFor } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

export const corpFlatline: Lesson = {
  seed: 'line-457',
  decksOnly: true,
  steps: [
    corp(
      'Win without scoring an agenda',
      'Damage trashes random cards from the Runner’s hand. If they take more damage than they have cards, they flatline and the Corp wins. Choose Keep hand.',
      'keep',
    ),
    runner('keep'),
    corp(
      'Fund the attack',
      'A tag means you’ve tracked down the Runner. That lets you play End of the Line for 3 credits to deal 4 damage. Play Hedge Fund to pay for your plan.',
      'play', 'hedge_fund',
    ),
    corp(
      'Guard your deck',
      'Install Palisade on R&D. The Runner would have to get past it to reach the top card of your deck.',
      'play', 'palisade', 'rd',
    ),
    corp(
      'Set up a tag on HQ',
      'Install Ping on HQ. The Runner can see that ice guards your hand, but can’t see which ice it is.',
      'play', 'ping', 'hq',
    ),
    spotlight('runnerHand', corp(
      'Count the cards in their grip',
      'The Runner’s hand is called the grip. You can’t see the cards, but you can see the count. Choose End turn and watch that 5 fall as they play cards.',
      'end-turn',
    )),
    runner('play', 'sure_gamble'),
    runner('play', 'telework_contract'),
    runner('ability', 'telework_contract'),
    runner('run', undefined, 'hq'),
    spotlight('runnerHand', corp(
      'They ran on their last click',
      'The Runner has 3 cards and no clicks left to draw or remove a tag. Rez Ping for 2 credits. It gives a tag right away, before its subroutine fires.',
      'rez', 'ping',
    )),
    spotlight('tags', corp(
      'The first tag pays you',
      'Reality Plus rewards the first tag each turn. Choose Gain 2 credits. Ping ends the run. The tag stays.',
      v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined,
    )),
    runner('continue'),
    runner('end-turn'),
    spotlight('tags', corp(
      'Try trashing a resource',
      'You could win now. First, select Telework Contract, then Trash. Any Corp can spend 1 click and 2 credits to trash a tagged Runner’s resource. They keep the tag.',
      'trash-resource', 'telework_contract',
    )),
    spotlight('runnerHand', corp(
      'Check the grip before you strike',
      'With 4 cards, the Runner would lose all 4 and survive. They have only 3. Play End of the Line to remove the tag as a cost and deal 4 meat damage.',
      'play', 'end_of_the_line',
    )),
  ],
}
