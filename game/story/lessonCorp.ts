import type { Lesson } from './lessons.ts'
import { stepsFor, access, read, spotlight } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

const fund = spotlight('turn', corp(
  'Earn money with Hedge Fund',
  'The Corp gets 3 clicks each turn and draws a card for free. Play Hedge Fund. Like Sure Gamble, it costs 1 click and 5 credits and pays back 9.',
  'play',
  'hedge_fund',
))
const guard = corp(
  'Protect your hand',
  'A run is an attack on one of your servers. At HQ, the Runner can see a random card from your hand. Guard HQ with Whitespace, a defense called ice.',
  'play',
  'whitespace',
  'hq',
)
const office = corp(
  'Hide Offworld Office',
  'Install your agenda in Server 1, behind Palisade. This space is called the root. A crossed-out eye means facedown. You can read the card. The Runner sees only its back.',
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
  'Offworld Office needs 4 counters to score. Agendas never rez. Advance it facedown for 1 click and 1 credit to place the first counter.',
  'advance',
  'offworld_office',
))

// Chapter 4 starts with Palisade on Server 1. The second turn
// demonstrates scoring even after the last click has been spent.
export const corpIntro: Lesson = {
  seed: 'corp-intro-32',
  steps: [
    spotlight('hand', corp(
      'You’re the Corp',
      'Now Offworld Office is in your hand. As the Corp, you want to finish this secret project before the Runner steals it. Choose Keep hand.',
      'keep',
    )),
    runner('keep'),
    fund,
    guard,
    office,
    spotlight('turn', corp(
      'End your turn',
      'You’ve spent all 3 clicks. You keep your 9 credits. Facedown ice is off. As the Runner approaches, you can pay to rez it. That turns it faceup and activates it.',
      'end-turn',
    )),
    runner('play', 'sure_gamble'),
    runner('run', undefined, 'hq'),
    read({ card: 'whitespace', part: 'lines' }, corp(
      'Follow the arrows',
      'Rez Whitespace for 2 credits and no clicks. Each arrow starts a subroutine. The first takes the Runner from 9 credits to 6. Now the second ends the run.',
      'rez',
      'whitespace',
    )),
    runner('continue'),
    runner('run', undefined, 'remote1'),
    palisade,
    runner('continue'),
    runner('draw'),
    runner('end-turn'),
    corp(
      'Start your second turn',
      'Both pieces of ice stay active. Pass priority to skip using abilities now. Each Corp turn you get 3 fresh clicks and a free draw from R&D, your deck.',
      'continue',
    ),
    advance,
    corp(
      'Advance it again',
      'Both players see the counter, but the Runner can’t be sure this is an agenda. Some traps can be advanced too. Add a second counter.',
      'advance',
      'offworld_office',
    ),
    corp(
      'Get 2 counters with 1 click',
      'Play Seamless Launch for 1 credit. Like Hedge Fund, it’s a one-use card called an operation. After use it goes to Archives, your discard pile.',
      'play',
      'seamless_launch',
    ),
    corp(
      'Choose where the counters go',
      'Seamless Launch works on a card you installed on an earlier turn. Choose Offworld Office to bring it from 2 counters to 4.',
      'select',
      'offworld_office',
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'trigger' }, corp(
      '“When you score”',
      'Score Offworld Office even with no clicks left. You get 2 agenda points (AP). This time you’re the Corp, so you also gain 7 credits. That wins this lesson.',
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
      'You can redraw your starting hand once. Keep this one for Offworld Office. With these starter decks, the first to 6 agenda points (AP) wins. Standard games go to 7.',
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
