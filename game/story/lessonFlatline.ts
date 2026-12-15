import type { Lesson } from './lessons.ts'
import { spotlight, stepsFor } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

export const corpFlatline: Lesson = {
  seed: 'line-457',
  decksOnly: true,
  steps: [
    corp(
      'Can you win with no points?',
      'Each point of damage trashes a random card. If damage exceeds the Runner’s hand, they flatline and you win. Keep this hand.',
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
      'The Runner’s grip holds 5 hidden cards. End your turn and watch the count. When will the 4 damage from End of the Line be enough?',
      'end-turn',
    )),
    runner('play', 'sure_gamble'),
    runner('play', 'telework_contract'),
    runner('ability', 'telework_contract'),
    runner('run', undefined, 'hq'),
    spotlight('runnerHand', corp(
      'Their last click was a risk',
      'They’re down to 3 cards. Rez Ping for 2 credits. It tags them right away, and they have no clicks left to clear the tag.',
      'rez', 'ping',
    )),
    {
      ...spotlight('tags', corp(
        'Your identity rewards you',
        'The first time the Runner takes a tag each turn, Reality Plus lets you gain 2 credits or draw 2 cards. You can already afford the attack. Which reward do you want?',
        v => v.focus?.id === 'nbn_reality_plus' ? v.actions.find(a => a.mode === 'gain') : undefined,
      )),
      practice: true,
      alternatives: a => a.mode === 'draw',
    },
    runner('continue'),
    runner('end-turn'),
    {
      ...spotlight('tags', corp(
        'The tag outlasts the run',
        'With 3 cards, the Runner survives 3 damage. End of the Line spends the tag to deal 4. Strike now or first trash their resource for 1 click and 2 credits. Trashing it leaves the tag.',
        'trash-resource', 'telework_contract',
      )),
      practice: true,
      alternatives: a => a.kind === 'play' && a.id === 'end_of_the_line',
    },
    spotlight('runnerHand', corp(
      'Deal more damage than they can take',
      'Exactly 3 damage would empty their hand and leave them alive. Play End of the Line. It costs 3 credits and removes 1 tag to deal 4 meat damage.',
      'play', 'end_of_the_line',
    )),
  ],
}
