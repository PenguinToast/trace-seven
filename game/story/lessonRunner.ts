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
      'Steal Offworld Office for the 2 points shown on the left. Then the Corp can’t score it.',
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
      'Spend a click to run HQ. The Corp must pay to reveal the ice if they want it to stop you.',
      'run', undefined, 'hq',
    )),
    ...approachIce,
    read({ card: 'palisade', part: 'stop' }, runner(
      'A barrier blocks your way',
      'You can’t break this barrier yet. Let it stop you with 3 clicks left.',
      'continue',
    )),
    runner(
      'Look for a way through',
      'In the action panel, tap Draw 1. Spend 1 click to take the top card of your deck.',
      'draw',
    ),
    read({ card: 'cleaver', part: 'install' }, runner(
      'Install your first icebreaker',
      'Install Cleaver for 1 click and 3 credits. It stays in your rig to break barriers.',
      'play', 'cleaver',
    )),
    runner(
      'Try HQ again',
      'Palisade stayed on. Use your last click to run HQ again. Cleaver can help you during the run, even with no clicks left.',
      'run', undefined, 'hq',
    ),
    read({ card: 'cleaver', part: 'break' }, runner(
      'Break “End the run”',
      'Match or beat the ice’s strength. Cleaver has 3 to Palisade’s 2. Pay 1 credit to break it.',
      'dynamic-ability', 'cleaver',
    )),
    runner(
      'Past the barrier',
      'The subroutine won’t fire this time. Palisade stays. Approach HQ to see a random card.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'trigger' }, runner(
      'Who gets the bonus?',
      'Only the Corp can earn that bonus. Steal Offworld Office for 2 points.',
      access('offworld_office', 'steal'),
    ))),
    runner(
      'Where did the other agenda go?',
      'To keep just 5 cards in HQ, the Corp discarded one facedown to Archives. End your turn and watch.',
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
      'Cleaver is still in your rig. Spend your last credit to break this Palisade too.',
      'dynamic-ability', 'cleaver',
    ),
    runner(
      'Search the discard pile',
      'HQ shows one random card. Approach Archives to see every discard.',
      approach('archives'),
    ),
    spotlight('points', read({ card: 'superconducting_hub', part: 'points' }, runner(
      'What’s this agenda worth?',
      'Add the number on the left to your 2 points. Steal to check your total.',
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
      'Steal from R&D before the Corp draws. Ice already guards it. Keep your hand and get in on 3 different turns.',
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
      'A code gate guards R&D. Install Unity, your decoder, for 3 credits.',
      'play',
      'unity',
    ),
    spotlight('memory', read({ card: 'conduit', part: 'install' }, runner(
      'Install Conduit',
      'Install Conduit for 4 credits to see more of R&D. Conduit and Unity each use 1 of your 4 memory units.',
      'play',
      'conduit',
    ))),
    read({ card: 'conduit', part: 'counter' }, runner(
      'Run R&D directly',
      'Select R&D for your last click. If you get in, Conduit offers a counter when the run ends.',
      'run', undefined, 'rd',
    )),
    corp('rez', 'whitespace'),
    read({ card: 'whitespace', part: 'lines' }, runner(
      'Get past Whitespace',
      'Use Break all on Unity. Your last 2 credits cancel both subroutines.',
      'dynamic-ability',
      'unity',
    )),
    runner(
      'Look at the top card',
      'Jack out means retreat. Approach R&D to breach it. You’ll access the top card and see what it does.',
      approach('rd'),
    ),
    runner(
      'You know what’s coming',
      'Seamless Launch is a one-use operation. Leave it on top. Now you know what the Corp will draw.',
      access('seamless_launch', 'leave'),
    ),
    read({ card: 'conduit', part: 'counter' }, runner(
      'Take your first counter',
      '“May” means you choose. Say Yes to take a free virus counter for your next run.',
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
      'The Corp drew the card you saw. Runners get no free draw. Spend 1 click to draw from your deck, the stack.',
      'draw',
    )),
    spotlight('turn', runner(
      'Earn a credit',
      'You need 2 credits to break Whitespace again. Tap Gain 1 to spend a click and earn the first.',
      'credit',
    )),
    read({ card: 'conduit', part: 'extra' }, runner(
      'Plan for two cards',
      'Each counter lets Conduit show 1 extra card. You keep the counter. Earn 1 more credit for Unity.',
      'credit',
    )),
    read({ card: 'conduit', part: 'run' }, runner(
      'This time, select Conduit',
      'The clock means 1 click. Run with Conduit to see 2 cards. You choose from here. Take a counter to see 3 next turn.',
      'ability', 'conduit',
    )),
  ],
}
