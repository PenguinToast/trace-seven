import type { Lesson } from './lessons.ts'
import { stepsFor, access, read, reveal, spotlight } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

const fund = spotlight('turn', corp(
  'Earn money with Hedge Fund',
  'Each Corp turn starts with a free draw and 3 clicks. Play Hedge Fund with your first click. You pay all 5 credits, then collect 9.',
  'play',
  'hedge_fund',
))
const guard = corp(
  'Protect your hand',
  'The Runner can attack your hand, HQ. Install Whitespace there for 1 click. Ice starts facedown and off. Only you can see what it does.',
  'play',
  'whitespace',
  'hq',
)
const office = corp(
  'Hide Offworld Office',
  'Projects need a space of their own, called a remote server. Install Offworld Office in Server 1 behind Palisade. The crossed-out eye means only you can see its face.',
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
      'You’re the Corp',
      'Offworld Office is in your hand now. Keep these cards. You’ll hide the agenda, protect it and finish it to claim its 2 points before the Runner can.',
      'keep',
    )),
    runner('keep'),
    reveal(['clicks', 'credits'], fund),
    reveal(['hq', 'ice'], guard),
    reveal(['remote1'], office),
    spotlight('turn', corp(
      'End your turn',
      'You’ve spent all 3 clicks. End your turn. When the Runner approaches your ice, you can pay credits to reveal it and switch it on. That’s called rezzing.',
      'end-turn',
    )),
    reveal(['bothCredits'], runner('play', 'sure_gamble')),
    runner('run', undefined, 'hq'),
    read({ card: 'whitespace', part: 'lines' }, corp(
      'Turn on Whitespace',
      'The Runner is attacking HQ. Rez Whitespace for 2 credits. The first arrow takes them from 9 credits to 6. At 6 or less, the second arrow ends the run.',
      'rez',
      'whitespace',
    )),
    runner('continue'),
    runner('run', undefined, 'remote1'),
    corp(
      'Why can’t Cleaver help?',
      'Now they’re after Server 1. You can see Cleaver in their hand, but they must install it to break a barrier. Rez Palisade for 3 credits to stop them.',
      'rez', 'palisade',
    ),
    runner('continue'),
    runner('draw'),
    runner('end-turn'),
    corp(
      'Start your second turn',
      'Your agenda is safe for now. Both pieces of ice stay on, even on the next run. Choose Start turn for your free draw and 3 fresh clicks.',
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
