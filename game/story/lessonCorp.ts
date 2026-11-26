import type { Lesson } from './lessons.ts'
import { stepsFor, access } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

const fund = corp(
  'Turn 5 credits into 9',
  'You draw 1 card for free each turn. You have 3 clicks (◆) to spend on actions. Play Hedge Fund. Spend 1 click and 5 credits (₡) to get 9 credits back.',
  'play',
  'hedge_fund',
)
const guard = corp(
  'Install ice at HQ',
  'At HQ, the Runner can see a random card from your hand and steal it if it’s an agenda. Select Whitespace, then HQ. Installing this defense, called ice, costs 1 click and 0 credits.',
  'play',
  'whitespace',
  'hq',
)
const office = corp(
  'What does facedown mean?',
  'Palisade’s striped edge and crossed-out eye mean it’s facedown. You see its face. The Runner sees its back. Install Offworld Office facedown behind it in Server 1, your remote.',
  'play',
  'offworld_office',
  'remote1',
)
const palisade = corp(
  'Stop the run on Server 1',
  'Rez Palisade for 3 credits. The Runner has no icebreaker to cancel its “End the run” subroutine. They’ll see Palisade, but your agenda stays hidden.',
  'rez',
  'palisade',
)
const advance = corp(
  'Advance a facedown agenda',
  'You don’t rez agendas. Select Offworld Office to advance it. Spend 1 click and 1 credit to add 1 advancement counter. This agenda needs 4 counters to score 2 points.',
  'advance',
  'offworld_office',
)

// Chapter 4 starts with Palisade on Server 1. The second turn
// demonstrates scoring even after the last click has been spent.
export const corpIntro: Lesson = {
  seed: 'corp-intro-32',
  steps: [
    corp(
      'Keep your first agenda',
      'Agendas are projects worth points. Score Offworld Office in a server guarded by ice to win this lesson. You can redraw your starting hand once, but you already have the agenda. Choose Keep hand.',
      'keep',
    ),
    runner('keep'),
    fund,
    guard,
    office,
    corp(
      'Save credits for defense',
      'A run is an attack on a server. Your ice is off. As the Runner approaches, you can pay to rez it. That flips it faceup and activates it. End turn. Your 9 credits carry over.',
      'end-turn',
    ),
    runner('play', 'sure_gamble'),
    runner('run', undefined, 'hq'),
    corp(
      'Rez Whitespace at HQ',
      'Pay 2 credits and no clicks. Its instructions (subroutines) fire in order. First the Runner drops from 9 credits to 6. At 6 or fewer, the next subroutine ends the run.',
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
      'Your ice stays on',
      'Both runs stopped. Rezzed ice works again on future runs. Priority is your chance to use abilities. Choose Pass priority to take your free draw. You keep all 3 clicks.',
      'continue',
    ),
    advance,
    corp(
      'What can the Runner see?',
      'The Runner sees the 1 beside the double arrows, but the agenda is still facedown. Some traps can be advanced too. Add a second counter to Offworld Office.',
      'advance',
      'offworld_office',
    ),
    corp(
      'Get 2 counters in 1 click',
      'Only 1 click left. Play Seamless Launch for 1 credit. Like Hedge Fund, it’s an operation. You use it once, then it goes to Archives, your discard pile.',
      'play',
      'seamless_launch',
    ),
    corp(
      'Finish Offworld Office',
      'Seamless Launch adds counters to a card you installed on an earlier turn. Select Offworld Office in Server 1 to bring it from 2 counters to 4.',
      'select',
      'offworld_office',
    ),
    corp(
      'Score your first 2 points',
      'Select Score on Offworld Office. You need no clicks or credits. It moves faceup to your score area for 2 agenda points (AP). Its ability pays you 7 credits. You win!',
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
      'Race to 6 agenda points',
      'With these starter decks, the first to 6 points wins. Standard games go to 7. You’ll build a server, then finish the game on your own. Choose Keep hand.',
      'keep',
    ),
    runner('keep'),
    fund,
    guard,
    corp(
      'Guard R&D, your deck',
      'At R&D, the Runner can see the top card and steal it if it’s an agenda. Select Diviner, then R&D. This uses your last click.',
      'play',
      'diviner',
      'rd',
    ),
    corp(
      'Budget for two runs',
      'Your ice is facedown and inactive. When the Runner approaches ice on a run, you can pay to rez it. That turns it faceup and activates it. End turn. Your credits carry over.',
      'end-turn',
    ),
    runner('run', undefined, 'rd'),
    corp(
      'Keep Diviner hidden',
      'Choose Leave unrezzed. The Runner passes Diviner without seeing it. You risk the top card of R&D but save 2 credits. Diviner stays here. You can rez it on a later run.',
      'continue',
    ),
    runner('continue'),
    runner(access('whitespace', 'leave')),
    runner('run', undefined, 'hq'),
    corp(
      'Protect the agenda in HQ',
      'You know HQ holds an agenda. Rez Whitespace for 2 credits. Its instructions (subroutines) cut the Runner’s credits from 5 to 2, then stop the run. Whitespace stays on.',
      'rez',
      'whitespace',
    ),
    runner('continue'),
    runner('play', 'creative_commission'),
    runner('end-turn'),
    corp(
      'Build a remote server',
      'Select Palisade, then New remote. You’re building Server 1 with ice in front. The space behind the ice is the root. That’s where you’ll install your agenda.',
      'play',
      'palisade',
      'new',
    ),
    office,
    advance,
    corp(
      'Plan how to spend 6 credits',
      'The Runner sees that first counter and may suspect an agenda. End turn. You have 3 credits to rez Palisade and 3 to finish the agenda on your next turn.',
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
      'Finish your first score',
      'Choose Pass priority for your free draw. Then you’re in control. Advance Offworld Office 3 times and score it for free. You’ll have 2 of 6 points. Try Hint for advice.',
      'continue',
    ),
  ],
}
