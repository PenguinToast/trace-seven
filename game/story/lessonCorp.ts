import type { Lesson } from './lessons.ts'
import { stepsFor, access, read, reveal, spotlight } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

const fund = spotlight('credits', read({ card: 'hedge_fund', part: 'cost' }, corp(
  'Pay for defenses',
  'Credits are money. You start with 5. Play Hedge Fund. Pay the circled 5, then collect 9. You’ll need those credits to turn on your defenses.',
  'play',
  'hedge_fund',
)))
const guard = read({ card: 'whitespace', part: 'rez' }, corp(
  'Put a defense in their way',
  'Select Whitespace, then HQ. Spend a click to install this defense, called ice. The 2 is what you’ll pay to turn it on (rez it) during a run.',
  'play',
  'whitespace',
  'hq',
))
const office = corp(
  'Hide Offworld Office',
  'To score an agenda you need to move it out of HQ. Install Offworld Office in Server 1, a remote server. Palisade already guards it.',
  'play',
  'offworld_office',
  'remote1',
)
const palisade = corp(
  'Stop the run on Server 1',
  'Rez Palisade for 3 credits. Its one instruction (a subroutine) says “End the run.” The Runner has no icebreaker to cancel it. Your agenda stays hidden.',
  'rez',
  'palisade',
)
const advance = read({ card: 'offworld_office', part: 'advance' }, corp(
  'Work toward scoring',
  'The 4 at the top right tells you how many counters you need to score Offworld Office. Choose Advance to add one for 1 click and 1 credit.',
  'advance',
  'offworld_office',
))

// Chapter 4 starts with Palisade on Server 1. The second turn
// demonstrates scoring even after the last click has been spent.
export const corpIntro: Lesson = {
  seed: 'corp-intro-32',
  openHands: true,
  steps: [
    spotlight('hand', corp(
      'How could you stop that theft?',
      'Now you’re the Corp. Keep Offworld Office safe long enough to score its 2 points yourself. Choose Keep hand. You get a free draw and 3 clicks each turn.',
      'keep',
    )),
    runner('keep'),
    reveal(['clicks', 'credits'], fund),
    reveal(['hq', 'ice'], guard),
    reveal(['remote1'], office),
    spotlight('turn', corp(
      'What can the Runner see?',
      'An agenda is in Server 1 and another is still in HQ. The crossed-out eye marks facedown cards. You see the front. The Runner sees the back. Both defenses are off. End your turn.',
      'end-turn',
    )),
    reveal(['bothCredits'], runner('play', 'sure_gamble')),
    runner('run', undefined, 'hq'),
    read({ card: 'whitespace', part: 'lines' }, corp(
      'Turn on Whitespace',
      'They’re after HQ. Rez Whitespace for 2 credits to reveal it and switch it on. Each arrow is a subroutine. The first drops them from 9 credits to 6, so the second stops the run.',
      'rez',
      'whitespace',
    )),
    runner('continue'),
    runner('run', undefined, 'remote1'),
    read({ card: 'palisade', part: 'stop' }, corp(
      'Protect Offworld Office',
      'HQ held. Now they’re after Server 1. Rez Palisade for 3 credits. Its only arrow says “End the run.” Leave it off and they’d walk right in.',
      'rez', 'palisade',
    )),
    runner('continue'),
    runner('draw'),
    runner('end-turn'),
    corp(
      'Start your second turn',
      'Both defenses stay on. They bought you a turn to finish Offworld Office. Choose Start turn for your free draw and 3 fresh clicks.',
      'continue',
    ),
    advance,
    corp(
      'Advance it again',
      'The Runner sees the counter and may guess it’s an agenda. The card itself stays facedown until you score it. Agendas never rez. Advance it again.',
      'advance',
      'offworld_office',
    ),
    corp(
      'Get 2 counters with 1 click',
      'You need 2 more counters before the Runner gets another turn. Spend your last click and 1 credit on Seamless Launch. It adds both.',
      'play',
      'seamless_launch',
    ),
    corp(
      'Choose where the counters go',
      'Seamless Launch works on a card you installed before this turn. Choose Offworld Office. It’ll have all 4 counters.',
      'select',
      'offworld_office',
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'trigger' }, corp(
      'Score your first agenda',
      'Choose Score. It costs no click. You get 2 points and a bonus of 7 credits. That wins this lesson. In a standard game, the first to 7 points wins.',
      'score',
      'offworld_office',
    ))),
  ],
}

// A starter game with no preinstalled cards. Hand over control just
// before the player has enough clicks and credits for the first score.
export const corpGame: Lesson = {
  seed: 'corp-game-281',
  steps: [
    spotlight('points', corp(
      'Your first full game',
      'Race to 6 points with starter decks. Standard games go to 7. You can redraw once. Keep this hand for the agenda, ice to guard it and money to turn the ice on.',
      'keep',
    )),
    runner('keep'),
    fund,
    guard,
    corp(
      'What else can the Runner steal?',
      'An agenda is at risk even before you draw it. Install Diviner on R&D to guard the top card of your deck.',
      'play',
      'diviner',
      'rd',
    ),
    corp(
      'Which ice is worth turning on?',
      'End your turn. Both pieces of ice are still off. Each time the Runner approaches one, weigh what’s at risk against what it costs to rez.',
      'end-turn',
    ),
    runner('run', undefined, 'rd'),
    corp(
      'Take a chance on R&D',
      'You don’t know the top card. Even if you rez Diviner, it might let the Runner through. Choose Leave unrezzed. You save 2 credits and keep this ice hidden.',
      'continue',
    ),
    runner('continue'),
    runner(access('whitespace', 'leave')),
    runner('run', undefined, 'hq'),
    corp(
      'Defend the agenda in HQ',
      'You know Offworld Office is here. Rez Whitespace for 2 credits. Its first line drops the Runner from 5 credits to 2. At 6 or fewer, the next line stops them.',
      'rez',
      'whitespace',
    ),
    runner('continue'),
    runner('play', 'creative_commission'),
    runner('end-turn'),
    corp(
      'Make a place to score',
      'Select Palisade, then New remote. Each piece of ice already there would add 1 credit to the install cost. The first costs nothing to install.',
      'play',
      'palisade',
      'new',
    ),
    office,
    advance,
    spotlight('turn', corp(
      'Can you afford to defend and score?',
      'The Runner can see that counter. Expect a run. Of your 6 credits, 3 can turn on Palisade and 3 can finish the agenda next turn. Choose End turn.',
      'end-turn',
    )),
    runner('draw'),
    runner('draw'),
    runner('play', 'pennyshaver'),
    runner('run', undefined, 'remote1'),
    palisade,
    runner('continue'),
    runner('end-turn'),
    corp(
      'From here, you choose every move',
      'Choose Start turn. Try advancing Offworld Office 3 more times, then score it for 2 points and 7 credits. Reuse Server 1 to reach 6 points. Need ideas? Try Hint.',
      'continue',
    ),
  ],
}
