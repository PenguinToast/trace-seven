import type { Lesson } from './lessons.ts'
import type { Side } from '../types.ts'

type Step = Lesson['steps'][number]

const pick =
  (side: Side, kind: string, id?: string, server?: string): Step['pick'] =>
  (v) =>
    v.side === side
      ? v.actions.find((a) => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
      : undefined

const corp = (title: string, text: string, kind: string, id?: string, server?: string): Step => ({
  title,
  text,
  pick: pick('corp', kind, id, server),
})
const runner = (kind: string, id?: string, server?: string): Step => ({
  pick: pick('runner', kind, id, server),
})

const fund = corp(
  'Fund your first turn',
  'The Corp draws a card at the start of each turn, then has three actions called clicks. Spend one on Hedge Fund. Pay 5 credits and get 9 back.',
  'play',
  'hedge_fund',
)
const guard = corp(
  'Protect your hand',
  'HQ is your hand. The Runner can steal an agenda there. Select Whitespace in your hand, then HQ on the table. The first ice on a server is free to install.',
  'play',
  'whitespace',
  'hq',
)
const office = corp(
  'Give the agenda a home',
  'Install Offworld Office in Server 1, behind Palisade. It goes in facedown. The Runner can see that you put something there, but can’t see what it is.',
  'play',
  'offworld_office',
  'remote1',
)
const palisade = corp(
  'Stop the run',
  'Rez Palisade for 3 credits. This barrier gets extra strength on a remote. The Runner has no breaker installed, so its “End the run” subroutine will fire.',
  'rez',
  'palisade',
)
const advance = corp(
  'Advance Offworld Office',
  'Select the agenda in Server 1. Advance it for one click and 1 credit. Offworld Office needs four counters before you can score its 2 points.',
  'advance',
  'offworld_office',
)

// Chapter 4 starts with Palisade on Server 1. The second turn
// demonstrates scoring even after the last click has been spent.
export const corpIntro: Lesson = {
  seed: 'corp-intro-32',
  steps: [
    corp(
      'Play as Dr. Célia Vale',
      'Your rescue program is about to be erased. Score an agenda behind ice to stop the wipe. Keep this hand for Offworld Office. Server 1 already has ice.',
      'keep',
    ),
    runner('keep'),
    fund,
    guard,
    office,
    corp(
      'Let the Runner move',
      'End your turn. Your ice is still off. Keep an eye on the Runner’s turn. You can pay to switch on a piece of ice when they approach it.',
      'end-turn',
    ),
    runner('play', 'sure_gamble'),
    runner('run', undefined, 'hq'),
    corp(
      'Turn on Whitespace',
      'Pay 2 credits to turn on (rez) Whitespace. Its instructions, called subroutines, fire in order. The first drops the Runner from 9 credits to 6. The second ends the run.',
      'rez',
      'whitespace',
    ),
    runner('continue'),
    runner('run', undefined, 'remote1'),
    palisade,
    runner('continue'),
    runner('draw'),
    runner('end-turn'),
    corp(
      'Check your defenses',
      'Both runs stopped. Your ice stays on, so you won’t pay for it again next turn. Pass to take your free draw and begin spending clicks.',
      'continue',
    ),
    advance,
    corp(
      'Put on a second counter',
      'Advance the same agenda again. The Runner can see these counters. Let’s finish before they get another turn.',
      'advance',
      'offworld_office',
    ),
    corp(
      'Use your last click',
      'Seamless Launch costs 1 credit and adds two counters to a card installed on an earlier turn. Play it now.',
      'play',
      'seamless_launch',
    ),
    corp(
      'Choose the agenda',
      'Put both counters on Offworld Office. That brings it to four. Even with no clicks left, you can score before your turn ends.',
      'select',
      'offworld_office',
    ),
    corp(
      'Stop the wipe',
      'Score Offworld Office for free. Normally you need 7 agenda points to win. Here, scoring one agenda behind ice saves the rescue program.',
      'score',
      'offworld_office',
    ),
  ],
}

// An ordinary starter game with no preinstalled cards. Release both
// players just before the Corp can turn its opening investment into a score.
export const corpGame: Lesson = {
  seed: 'corp-game-281',
  steps: [
    corp(
      'Play for six points',
      'You score agendas. The Runner steals them. These smaller starter decks play to 6 points. The usual target is 7. Keep this hand for the money, ice and two-point agenda.',
      'keep',
    ),
    runner('keep'),
    fund,
    guard,
    corp(
      'Protect your deck',
      'Install Diviner on R&D, your deck. The Runner can steal agendas from the top before you ever draw them. Save Palisade to protect a scoring server next turn.',
      'play',
      'diviner',
      'rd',
    ),
    corp(
      'Set a budget',
      'End your turn. Installed ice starts facedown and inactive. When the Runner approaches, you decide whether to pay to turn it on (rez it).',
      'end-turn',
    ),
    runner('run', undefined, 'rd'),
    corp(
      'Take a calculated risk',
      'Leave Diviner off for now. You risk the top card of R&D, but save 2 credits. You know there’s an agenda in HQ and you’ll need money to score it.',
      'continue',
    ),
    runner('continue'),
    runner('choice'),
    runner('run', undefined, 'hq'),
    corp(
      'Spend where it matters',
      'Rez Whitespace for 2 credits. The Runner has no breaker installed. They’ll lose 3 credits, then the run ends because they have 6 or fewer left.',
      'rez',
      'whitespace',
    ),
    runner('continue'),
    runner('play', 'creative_commission'),
    runner('end-turn'),
    corp(
      'Build a remote',
      'You need a remote server to score an agenda. Install Palisade and choose New remote. That creates Server 1 with a barrier in front of it.',
      'play',
      'palisade',
      'new',
    ),
    office,
    advance,
    corp(
      'Watch the remote',
      'End your turn. The Runner can see the counter. Of your 6 credits, set aside 3 to rez Palisade and 3 to finish advancing the agenda.',
      'end-turn',
    ),
    runner('draw'),
    runner('draw'),
    runner('play', 'pennyshaver'),
    runner('run', undefined, 'remote1'),
    palisade,
    runner('continue'),
    runner('end-turn'),
    corp(
      'Take control',
      'Pass and the game is yours to play. Try advancing Offworld Office three more times, then score it for free before ending your turn. You’ll gain 2 points and 7 credits.',
      'continue',
    ),
  ],
}
