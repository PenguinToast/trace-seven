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
    ...[
      ...openingHand,
      runner('Where are the points?',
        'As the Runner, you earn points by stealing the Corp’s projects, called agendas. You can peek at Corp hand to see one. Choose Keep hand. The Corp goes first.',
        'keep'),
      ...watch('The Corp is saving up. Its hand is still unguarded.',
        corp('credit'), corp('credit'), corp('credit'), corp('end-turn'), corp('select', 'public_trail')),
    ].map(step => ({ ...step, prelude: true })),
    reveal(['hq', 'clicks'], spotlight('clicks', read({ card: 'offworld_office', part: 'agenda' }, runner(
      'Attack the Corp’s hand',
      'HQ is the Corp’s hand. Here’s a peek at an agenda hidden there. Attacking HQ is called a run. It costs 1 of your 4 actions, or clicks.',
      'run', undefined, 'hq',
    )))),
    runner(
      'The way is open',
      'HQ is unguarded. Approach HQ to see one random card from the Corp’s hand. Looking at a card this way is called access.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'points' }, runner(
      'You found an agenda',
      'This time you found Offworld Office. Steal it for 2 points. The Corp can’t score it now.',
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
      'That run cost you 1 click and the Corp 3 credits. Now you know it’s a barrier. Draw a card to look for a way through.',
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
    {
      ...runner(
        'Another copy of Palisade',
        'You’ve beaten this barrier before. How can you get past it with 1 credit?',
        'dynamic-ability', 'cleaver',
      ),
      practice: true,
    },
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
      'R&D is the Corp’s deck. Keep this hand and get into R&D on 3 different turns. You don’t have to find an agenda.',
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
    {
      ...read({ card: 'conduit', part: 'counter' }, runner(
        'Want to see more cards?',
        'You can put a free virus counter on Conduit. Each counter lets you see one more card when you run R&D with Conduit.',
        accept('conduit'),
      )),
      practice: true,
      alternatives: a => a.answer === false,
    },
    runner(
      'One breach down, two to go',
      'End your turn. You’ll plan the next one yourself. Get into R&D on two more turns. Seeing extra cards still counts as one visit.',
      'end-turn',
    ),
    corp('play', 'superconducting_hub', 'remote1'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
  ],
}
