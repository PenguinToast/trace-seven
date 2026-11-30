import type { Lesson } from './lessons.ts'
import { stepsFor, access, approach, accept, read, reveal, spotlight, watch } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')
const openingHand = watch('The Corp is looking over its opening hand.', corp('keep'))
const approachIce = watch('You reached the ice. Will the Corp pay to turn it on?', corp('rez', 'palisade'))

// In the opening exercise nothing is installed. One run earns points.
// No need to spend money, play a card or study the rest of the table yet.
export const firstRun: Lesson = {
  seed: 'theft-27',
  openHands: true,
  steps: [
    ...openingHand,
    spotlight('hand', runner(
      'Where are the points?',
      'As the Runner, you earn points by stealing the Corp’s projects, called agendas. You can peek at Corp hand to see one. Choose Keep hand. The Corp goes first.',
      'keep',
    )),
    ...watch('The Corp is saving up. Its hand is still unguarded.',
      corp('credit'), corp('credit'), corp('credit'), corp('end-turn'), corp('select', 'public_trail')),
    reveal(['hq', 'clicks'], spotlight('clicks', runner(
      'Attack the Corp’s hand',
      'Each lit diamond is one action, called a click. You get 4 each turn. Spend 1 to attack HQ, the server for the Corp’s hand. This attack is called a run.',
      'run', undefined, 'hq',
    ))),
    runner(
      'The way is open',
      'Nothing guards HQ. Choose Approach HQ to get in. You’ll see one card at random. That’s called accessing a card. Peeking here doesn’t let you pick.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'points' }, runner(
      'You found an agenda',
      'The number on the left tells you what Offworld Office is worth. Choose Steal to claim its 2 points. The Corp loses its chance to score this copy.',
      access('offworld_office', 'steal'),
    ))),
  ],
}

// Follow the Corp lesson with the same target behind a real defense.
// One failed run, then draw and install the answer. On the next turn,
// watch the Corp install new ice in front of the discarded agenda.
export const runnerIntro: Lesson = {
  seed: 'two-barriers-168',
  setup: { corp: { hand: ['offworld_office', 'superconducting_hub', 'palisade', 'palisade'] } },
  openHands: true,
  steps: [
    ...openingHand,
    spotlight('hand', runner(
      'Back to HQ',
      'Peek at Corp hand. There are two agendas to steal this time. Choose Keep hand and watch what the Corp puts in front of HQ.',
      'keep',
    )),
    ...watch('Watch HQ. The Corp can guard its hand, too.',
      reveal(['hq', 'ice'], corp('play', 'palisade', 'hq'))),
    ...watch('The Corp moved a card from its hand to guard HQ. That facedown card is ice.',
      corp('draw'), corp('credit'), corp('end-turn'), corp('select', 'superconducting_hub')),
    reveal(['clicks', 'credits', 'bothCredits'], runner(
      'Find out what’s guarding HQ',
      'You saw how ice protects a server. Spend your first click to run HQ. If the Corp wants this ice to stop you, they’ll have to pay to reveal it.',
      'run', undefined, 'hq',
    )),
    ...approachIce,
    read({ card: 'palisade', part: 'stop' }, runner(
      'A barrier blocks your way',
      'Look at the type on Palisade. It’s a barrier. You have nothing in play that can stop its subroutine yet. Let Palisade end the run. You’ll still have 3 clicks.',
      'continue',
    )),
    runner(
      'Look for a way through',
      'Nothing in your hand can break a barrier. Choose Draw 1. For 1 click, the top card of your deck goes into your hand.',
      'draw',
    ),
    read({ card: 'cleaver', part: 'install' }, runner(
      'Install your first icebreaker',
      'Cleaver is a program that breaks barrier subroutines. Install it for 1 click and 3 credits. It stays in play in your rig, ready to use on every run.',
      'play', 'cleaver',
    )),
    runner(
      'Try HQ again',
      'Palisade stayed on. Use your last click to run HQ again. Cleaver can help you during the run, even with no clicks left.',
      'run', undefined, 'hq',
    ),
    read({ card: 'cleaver', part: 'break' }, runner(
      'Break “End the run”',
      'Your breaker must be at least as strong as the ice. Cleaver has 3 strength to Palisade’s 2. Select Cleaver to break the line for 1 credit. No click needed.',
      'dynamic-ability', 'cleaver',
    )),
    runner(
      'Past the barrier',
      'Breaking that line stops it from firing this time. Palisade itself stays. Choose Approach HQ to access a random card.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'trigger' }, runner(
      'Who gets the bonus?',
      '“When you score” means only the Corp can earn the 7 credits. Steal Offworld Office. You get its 2 points and deny the Corp that bonus.',
      access('offworld_office', 'steal'),
    ))),
    runner(
      'Where did the other agenda go?',
      'To keep at most 5 cards in HQ, the Corp discarded 1 facedown. Discards go to Archives. You can steal agendas there, too. End your turn and watch what the Corp protects.',
      'end-turn',
    ),
    ...watch('Archives holds 1 card, the one the Corp discarded facedown. Watch what the Corp does next.',
      reveal(['archives'], corp('play', 'palisade', 'archives'))),
    ...watch('The Corp just moved a second piece of ice from its hand to guard Archives.',
      corp('credit'), corp('credit'), corp('end-turn')),
    runner(
      'Why guard a discard?',
      'The Corp just installed ice in front of Archives. What are they trying to keep you from seeing? Run Archives.',
      'run', undefined, 'archives',
    ),
    ...approachIce,
    runner(
      'Another copy of Palisade',
      'It’s a new turn and a different server, but Cleaver is still in your rig. Use it again for your last credit.',
      'dynamic-ability', 'cleaver',
    ),
    runner(
      'Search the discard pile',
      'In HQ you got to see one card at random. Choose Approach Archives. Here you can see every discarded card.',
      approach('archives'),
    ),
    spotlight('points', read({ card: 'superconducting_hub', part: 'points' }, runner(
      'What’s this agenda worth?',
      'Look at the number on the left of Superconducting Hub. Add it to your 2 points, then steal it to check your total.',
      access('superconducting_hub', 'steal'),
    ))),
  ],
}

export const runnerTerms: Lesson = {
  seed: 'terms-22',
  steps: [
    corp('keep'),
    runner(
      'Where else can you steal agendas?',
      'At R&D you can steal an agenda before the Corp draws it. This lesson starts with ice guarding that deck. Keep your hand. Get in on 3 different turns to win.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    runner(
      'Fund your first run',
      'Play Sure Gamble to reach 9 credits. You need 7 to install two programs and 2 to get through the ice on R&D.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Put your decoder to work',
      'Now you’ll see why Unity was worth keeping. Here’s a hint for this lesson. The ice at R&D is a code gate. Install Unity for 3 credits.',
      'play',
      'unity',
    ),
    spotlight('memory', read({ card: 'conduit', part: 'install' }, runner(
      'Install Conduit',
      'R&D usually shows you just the top card. Conduit can show you more. Install it for 4 credits. Programs use memory. Unity and Conduit each use 1 of your 4 units.',
      'play',
      'conduit',
    ))),
    read({ card: 'conduit', part: 'counter' }, runner(
      'First, run from the server',
      'Select R&D to spend your last click on a run. If you get in, Conduit’s first ability will offer you a counter when the run ends.',
      'run', undefined, 'rd',
    )),
    corp('rez', 'whitespace'),
    read({ card: 'whitespace', part: 'lines' }, runner(
      'Get past Whitespace',
      'This code gate has two subroutines. Use Break all on Unity. Your last 2 credits cancel both.',
      'dynamic-ability',
      'unity',
    )),
    runner(
      'Look at the top card',
      'You’re past the ice. Jack out means retreat. Choose Approach R&D to get inside. That’s a breach. You’ll access the top card, which means you get to see it.',
      approach('rd'),
    ),
    runner(
      'You know what’s coming',
      'Remember using Seamless Launch to finish an agenda? It’s a one-use Corp card called an operation. Leave it on top. Now you know what the Corp will draw.',
      access('seamless_launch', 'leave'),
    ),
    read({ card: 'conduit', part: 'counter' }, runner(
      'Take your first counter',
      'The run is ending. Conduit says “you may,” so it’s your choice. Say Yes to put a virus counter on it for free. That counter can help on your next run.',
      accept('conduit'),
    )),
    runner(
      'One breach down, two to go',
      'Choose End turn. You keep your programs, the counter and any unspent credits. You’ll get 4 fresh clicks next turn.',
      'end-turn',
    ),
    corp('play', 'superconducting_hub', 'remote1'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    spotlight('hand', runner(
      'Draw from your stack',
      'The Corp drew the card you saw. There’s a fresh one on top of R&D. You get no free draw. Spend a click on Draw 1 to take a card from your own deck, the stack.',
      'draw',
    )),
    spotlight('turn', runner(
      'Earn a credit',
      'Whitespace is still on. You need 2 credits to break both subroutines again. Choose +1 credit to earn the first for 1 click.',
      'credit',
    )),
    read({ card: 'conduit', part: 'extra' }, runner(
      'Plan for two cards',
      'Conduit’s second ability lets you see 1 extra card per counter. With 1 counter, that’s 2 cards. You keep the counter. Choose +1 credit again for Unity.',
      'credit',
    )),
    read({ card: 'conduit', part: 'run' }, runner(
      'This time, select Conduit',
      'The clock before the colon means spend 1 click. Select Conduit for 2 cards. R&D alone gives you 1. From here you choose. Take a counter and aim for 3 cards next turn.',
      'ability', 'conduit',
    )),
  ],
}
