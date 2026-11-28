import type { Lesson } from './lessons.ts'
import { stepsFor, access, read, spotlight } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

const fund = spotlight('turn', corp(
  'Earn money with Hedge Fund',
  'You drew a free card. You get 3 clicks as the Corp. Spend one on Hedge Fund. Pay 5 credits and gain 9.',
  'play',
  'hedge_fund',
))
const guard = corp(
  'Protect your hand',
  'What if the Runner attacks your hand? Install Whitespace in front of HQ. It starts facedown and switched off.',
  'play',
  'whitespace',
  'hq',
)
const office = corp(
  'Hide Offworld Office',
  'Install Offworld Office in Server 1, behind Palisade. You can read it. The crossed-out eye means the Runner sees only the back.',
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
  'Read the top-right 4',
  'To finish this project, you need 4 counters on it. Advance it once. That adds a counter for 1 click and 1 credit.',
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
      'This time Offworld Office is yours. Finish this project before the Runner steals it. Choose Keep hand.',
      'keep',
    )),
    runner('keep'),
    fund,
    guard,
    office,
    spotlight('turn', corp(
      'End your turn',
      'Your ice is still off. When the Runner approaches, you can pay to turn it on. That’s called rezzing. End your turn.',
      'end-turn',
    )),
    runner('play', 'sure_gamble'),
    runner('run', undefined, 'hq'),
    read({ card: 'whitespace', part: 'lines' }, corp(
      'Turn on Whitespace',
      'Rez Whitespace for 2 credits. Follow the arrows in order. The Runner loses 3 credits. That leaves them with 6, so the run ends.',
      'rez',
      'whitespace',
    )),
    runner('continue'),
    runner('run', undefined, 'remote1'),
    corp(
      'Why can’t Cleaver help?',
      'Cleaver could break this barrier, but the Runner hasn’t installed it. They can’t use it from their hand. Rez Palisade for 3 credits.',
      'rez', 'palisade',
    ),
    runner('continue'),
    runner('draw'),
    runner('end-turn'),
    corp(
      'Start your second turn',
      'Both defenses stay on. Choose Pass priority to skip this chance to use an ability. Watch for your free draw.',
      'continue',
    ),
    advance,
    corp(
      'Advance it again',
      'The Runner sees the counter, but the card stays hidden. Unlike ice, agendas never rez. Add your second counter.',
      'advance',
      'offworld_office',
    ),
    corp(
      'Get 2 counters with 1 click',
      'You need 2 more counters and have just 1 click. Play Seamless Launch. This one-use card adds both.',
      'play',
      'seamless_launch',
    ),
    corp(
      'Choose where the counters go',
      'You installed Offworld Office last turn, so it qualifies. Select it to bring it up to 4 counters.',
      'select',
      'offworld_office',
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'trigger' }, corp(
      '“When you score”',
      'Score it for free, even with no clicks left. You’ll get 2 points. This time you scored it, so you also get the 7 credits.',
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
      'Keep a hand with an agenda',
      'You can redraw your starting hand once. Keep this one for Offworld Office. With these starter decks, the first to 6 agenda points wins. Standard games go to 7.',
      'keep',
    )),
    runner('keep'),
    fund,
    guard,
    corp(
      'Protect your deck',
      'R&D holds your deck. If the Runner gets in, they see the top card and can steal it if it’s an agenda. Install Diviner in front of R&D.',
      'play',
      'diviner',
      'rd',
    ),
    corp(
      'End your turn with 9 credits',
      'Your ice is facedown and inactive. On a run, you can pay to rez ice as the Runner approaches it. That turns it faceup and activates it.',
      'end-turn',
    ),
    runner('run', undefined, 'rd'),
    corp(
      'Let the Runner past Diviner',
      'Choose Leave unrezzed. You risk the top card of R&D but save 2 credits. Diviner stays hidden. You can rez it on a later run.',
      'continue',
    ),
    runner('continue'),
    runner(access('whitespace', 'leave')),
    runner('run', undefined, 'hq'),
    corp(
      'Spend 2 credits to defend HQ',
      'This time you know there’s an agenda at risk. Rez Whitespace. The Runner will drop from 5 credits to 2, low enough for Whitespace to end the run.',
      'rez',
      'whitespace',
    ),
    runner('continue'),
    runner('play', 'creative_commission'),
    runner('end-turn'),
    corp(
      'Build a remote server',
      'Select Palisade, then New remote. Installing ice costs 1 credit per piece of ice already there. Here Palisade costs 0 credits to install and 3 to rez.',
      'play',
      'palisade',
      'new',
    ),
    office,
    advance,
    spotlight('turn', corp(
      'Save 6 credits',
      'The Runner can see the counter and may suspect an agenda. End turn. You have 3 credits to rez Palisade and 3 to finish your agenda next turn.',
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
      'Take over from here',
      'Pass priority. Advance Offworld Office 3 times and score it for free. You’ll have 2 of 6 points. Reuse Server 1 for your next agenda. Try Hint for advice.',
      'continue',
    ),
  ],
}
