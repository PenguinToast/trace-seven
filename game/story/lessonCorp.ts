import type { Lesson } from './lessons.ts'
import type { View } from '../types.ts'
import { stepsFor, access, read, reveal, spotlight, watch } from './lessonSteps.ts'

const { teach: corp, opponent: runner } = stepsFor('corp')

const fund = spotlight('credits', read({ card: 'hedge_fund', part: 'cost' }, corp(
  'Pay for ice',
  'Start with 5 credits. Pay the circled 5 to play Hedge Fund, then gain 9 credits to rez your ice.',
  'play',
  'hedge_fund',
)))
const guard = read({ card: 'whitespace', part: 'rez' }, corp(
  'Protect HQ with ice',
  'Install Whitespace on HQ for 1 click. Pay 2 credits during a run to rez the ice and turn it on.',
  'play',
  'whitespace',
  'hq',
))
const office = corp(
  'Put the agenda behind the ice',
  'Install Offworld Office in Server 1. The space behind the ice is called the root.',
  'play',
  'offworld_office',
  'remote1',
)
const palisade = corp(
  'Stop the run on Server 1',
  'Rez Palisade for 3 credits. The Runner has no icebreaker to stop its “End the run” subroutine.',
  'rez',
  'palisade',
)
const advance = read({ card: 'offworld_office', part: 'advance' }, corp(
  'Work toward scoring',
  'The 4 at the top right means you need 4 advancement counters. Advance once for 1 click and 1 credit.',
  'advance',
  'offworld_office',
))

// Same objective as chapter 4. Here the player builds the server
// and installs every card themselves, one click at a time.
export const corpIntro: Lesson = {
  seed: 'corp-remote-12',
  setup: { corp: { hand: ['seamless_launch', 'offworld_office', 'hedge_fund', 'palisade'] } },
  openHands: true,
  steps: [
    spotlight('hand', corp(
      'How could you stop that theft?',
      'Now you’re the Corp. Keep this hand. You have an agenda, ice and credits to rez it. You draw a card and get 3 clicks each turn.',
      'keep',
    )),
    ...watch('HQ is your hand. The number on HQ counts the cards you’re holding.',
      reveal(['hq'], runner('keep'))),
    reveal(['clicks', 'credits'], fund),
    reveal(['remote1', 'ice'], read({ card: 'palisade', part: 'rez' }, corp(
      'Build a place to score',
      'Score in a remote server. Pick Palisade, then New remote. This creates Server 1 and installs Palisade as its first piece of ice.',
      'play', 'palisade', 'new',
    ))),
    office,
    spotlight('facedown', corp(
      'What can the Runner see?',
      'The Runner sees ice in front of a hidden card. Only you know it’s an agenda. End your turn.',
      'end-turn',
    )),
    ...watch('Will the Runner go after the card you just hid?', runner('run', undefined, 'remote1')),
    read({ card: 'palisade', part: 'stop' }, corp(
      'Rez Palisade',
      'Rez Palisade for 3 credits to turn it faceup. The arrow marks a subroutine that ends the run.',
      'rez', 'palisade',
    )),
    ...watch('Palisade is rezzed. The Runner has no way to break its subroutine.', runner('continue')),
    ...watch('Palisade stopped the Runner. Your agenda is safe while they stock up for another turn.',
      runner('play', 'sure_gamble'), runner('draw'), runner('credit'), runner('end-turn')),
    corp(
      'Start your second turn',
      'Palisade stays rezzed and your agenda stays hidden. Start your turn to draw and get 3 clicks.',
      'continue',
    ),
    advance,
    corp(
      'Advance it again',
      'The Runner sees the counter. Agendas never rez, so yours stays hidden until you score. Advance again.',
      'advance',
      'offworld_office',
    ),
    {
      ...corp(
        'Can you score this turn?',
        'Offworld Office has 2 counters and needs 4. With 1 click left, which card in your hand can add the rest?',
        'play', 'seamless_launch',
      ),
      practice: true,
      feedback: { offworld_office: 'Advance would add just 1 counter. Look in your hand for a card that adds 2.' },
    },
    corp(
      'Choose where the counters go',
      'Seamless Launch needs a card installed before this turn. Choose Offworld Office.',
      'select',
      'offworld_office',
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'trigger' }, corp(
      'Score your first agenda',
      'All 4 counters are in place. Score for 2 points without spending a click. Offworld Office also pays you 7 credits. That finishes this lesson.',
      'score',
      'offworld_office',
    ))),
  ],
}

const advancedOffice = (v: View) =>
  v.servers.some(s => s.root.some(f => f.id === 'offworld_office' && f.counters?.advancement))

// The last click on turn two determines how soon the Corp can score.
export const corpGame: Lesson = {
  seed: 'corp-game-281',
  steps: [
    spotlight('points', corp(
      'Your first full game',
      'Race to 6 agenda points in this starter game. Standard games go to 7. Keep this hand for its agenda, ice and credits.',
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
      'Which ice is worth rezzing?',
      'End your turn. Both pieces of ice are unrezzed. Each time the Runner approaches one, weigh what’s at risk against what it costs to rez.',
      'end-turn',
    ),
    runner('run', undefined, 'rd'),
    corp(
      'Take a chance on R&D',
      'Diviner might let the Runner through. Leave it unrezzed to save 2 credits and keep it hidden.',
      'continue',
    ),
    runner('continue'),
    runner(access('whitespace', 'leave')),
    runner('run', undefined, 'hq'),
    corp(
      'Defend the agenda in HQ',
      'Rez Whitespace for 2 credits. It cuts the Runner’s credits from 5 to 2, then stops them at 6 or fewer.',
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
    {
      ...read({ card: 'offworld_office', part: 'advance' }, corp(
        'Give the Runner a clue?',
        'Advance Offworld Office now to score next turn. The Runner will see the counter. Or gain 1 credit and leave the card unmarked.',
        'advance', 'offworld_office',
      )),
      practice: true,
      alternatives: a => a.kind === 'credit',
    },
    spotlight('turn', {
      ...corp(
        'Can you afford to defend and score?',
        'The Runner can see that counter. Expect a run. Of your 6 credits, 3 can rez Palisade and 3 can finish the agenda next turn. Choose End turn.',
        'end-turn',
      ),
      explain: v => advancedOffice(v) ? undefined : {
        text: 'You have 8 credits. Even with no counters, a hidden card can draw a run. Keep 3 credits for Palisade. End your turn.',
      },
    }),
    runner('draw'),
    runner('draw'),
    runner('play', 'pennyshaver'),
    runner('run', undefined, 'remote1'),
    palisade,
    runner('continue'),
    runner('end-turn'),
    {
      ...corp(
        'From here, you choose every move',
        'Start your turn. You have just enough to finish Offworld Office. The ice stays after you score. What else could you hide there?',
        'continue',
      ),
      explain: v => advancedOffice(v) ? undefined : {
        text: 'Start your turn. Offworld Office still needs 4 advancement counters. You can advance it 3 times this turn and once next turn. Palisade stays rezzed.',
      },
    },
  ],
}
