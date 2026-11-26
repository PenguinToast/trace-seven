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
  'Turn 5 credits into 9',
  'You drew a card for free. You have 3 clicks (◆) to spend on actions. Play Hedge Fund for 1 click. Pay all 5 credits (₡) and get 9 back.',
  'play',
  'hedge_fund',
)
const guard = corp(
  'Guard HQ with ice',
  'HQ is your hand. The Runner can steal an agenda there. Install ice to guard it. Select Whitespace, then HQ. That costs 1 click and 0 credits.',
  'play',
  'whitespace',
  'hq',
)
const office = corp(
  'Hide your agenda',
  'Server 1 is a remote, a place to build an agenda. Install Offworld Office there behind your ice, Palisade. Only you can see what you installed.',
  'play',
  'offworld_office',
  'remote1',
)
const palisade = corp(
  'Defend Server 1',
  'Your agenda is at risk. Rez Palisade for 3 credits. The Runner has no icebreaker to cancel its “End the run” instruction, so your agenda is safe.',
  'rez',
  'palisade',
)
const advance = corp(
  'Start work on the agenda',
  'Select Offworld Office to advance it. Each advance costs 1 click and 1 credit and adds 1 counter. You need 4 counters to score its 2 points.',
  'advance',
  'offworld_office',
)

// Chapter 4 starts with Palisade on Server 1. The second turn
// demonstrates scoring even after the last click has been spent.
export const corpIntro: Lesson = {
  seed: 'corp-intro-32',
  steps: [
    corp(
      'Find your first agenda',
      'Offworld Office is in your hand. The Corp usually needs 7 agenda points (AP). Here, score this one agenda behind ice to win. Choose Keep hand.',
      'keep',
    ),
    runner('keep'),
    fund,
    guard,
    office,
    corp(
      'Your credits carry over',
      'You used all 3 clicks and still have 9 credits. Choose End turn. The Runner gets 4 clicks and can spend one to attack a server. That’s a run.',
      'end-turn',
    ),
    runner('play', 'sure_gamble'),
    runner('run', undefined, 'hq'),
    corp(
      'Rez your ice at HQ',
      'Pay 2 credits to rez (turn on) Whitespace. Its instructions are called subroutines. First the Runner loses 3 credits. At 6 or fewer, the run ends.',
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
      'Begin your second turn',
      'Both runs stopped. Your ice stays on. Choose Pass priority to skip using abilities before your free draw. You keep all 3 clicks.',
      'continue',
    ),
    advance,
    corp(
      'Add a second counter',
      'The Runner sees the counter even though the agenda is facedown. Advance it again. You’ll be halfway to 4 counters with just 1 click left.',
      'advance',
      'offworld_office',
    ),
    corp(
      'Get 2 counters in 1 click',
      'Play Seamless Launch for 1 credit. Like Hedge Fund, it’s an operation. You use it once, then it goes to Archives, your discard pile.',
      'play',
      'seamless_launch',
    ),
    corp(
      'Place the counters',
      'Seamless Launch works on a card you installed on an earlier turn. Select Offworld Office to bring it from 2 counters to 4.',
      'select',
      'offworld_office',
    ),
    corp(
      'Score your first 2 points',
      'Score Offworld Office for free, even with 0 clicks. It moves to your score area and pays 7 credits. This one protected agenda wins the lesson.',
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
      'The usual target is 7 points. With these smaller decks, the first to 6 wins. Keep this hand for money, ice and an agenda worth 2 points.',
      'keep',
    ),
    runner('keep'),
    fund,
    guard,
    corp(
      'Guard R&D, your deck',
      'On a successful run here, the Runner sees the top card and can steal it if it’s an agenda. Install Diviner on R&D for your last click.',
      'play',
      'diviner',
      'rd',
    ),
    corp(
      'Keep money for defense',
      'End your turn. Your ice is facedown and inactive. When the Runner approaches it, you can pay to rez it (turn it on). This costs no clicks.',
      'end-turn',
    ),
    runner('run', undefined, 'rd'),
    corp(
      'Let this run through',
      'Choose Leave unrezzed. The Runner gets past Diviner. You risk the top card of R&D, but save 2 credits to defend the agenda you know is in HQ.',
      'continue',
    ),
    runner('continue'),
    runner('choice'),
    runner('run', undefined, 'hq'),
    corp(
      'Stop the run on HQ',
      'The Runner stole nothing from R&D. Now they could see a random card in HQ. Rez Whitespace for 2 credits. They’ll lose 3 credits and the run will end.',
      'rez',
      'whitespace',
    ),
    runner('continue'),
    runner('play', 'creative_commission'),
    runner('end-turn'),
    corp(
      'Build a remote server',
      'Select Palisade, then New remote. This creates Server 1 with ice in front. The space behind the ice, called the root, can hold an agenda.',
      'play',
      'palisade',
      'new',
    ),
    office,
    advance,
    corp(
      'Plan how to spend 6 credits',
      'The Runner can see that first counter. End your turn. You have 3 credits to rez Palisade if they run here and 3 to finish advancing next turn.',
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
      'Your turn to play freely',
      'Choose Pass priority to draw. Then try 3 advances on Offworld Office and score it for free. You’ll gain 2 points and 7 credits. Aim for 6 points.',
      'continue',
    ),
  ],
}
