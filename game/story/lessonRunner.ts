import type { Lesson } from './lessons.ts'
import { stepsFor, access, approach, accept, read, spotlight } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

// The Corp draws to six, spends its turn gaining credits and discards
// an agenda behind Palisade. Both runs pay off with a real theft.
export const runnerIntro: Lesson = {
  seed: 'first-301',
  openHands: true,
  steps: [
    corp('keep'),
    spotlight('hand', runner(
      'Steal two agendas',
      'Agendas are Corp projects worth points. Peek at the Corp’s hand to see two. Keep your own hand. The Corp goes first.',
      'keep',
    )),
    corp('credit'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    corp('select', 'superconducting_hub'),
    spotlight('clicks', runner(
      'Attack the Corp’s hand',
      'One agenda is still in HQ, the Corp’s hand. Each lit diamond is an action called a click. Spend one to attack HQ. That’s a run.',
      'run', undefined, 'hq',
    )),
    runner(
      'Which card will you get?',
      'Nothing guards HQ. Choose Approach HQ to get in. You’ll get one card at random, even though you can see the whole hand.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'points' }, runner(
      'Your first points',
      'You found Offworld Office! Steal it for 2 points. Look for the same three hexagons on the card and your score bar.',
      access('offworld_office', 'steal'),
    ))),
    spotlight('credits', read({ card: 'sure_gamble', part: 'cost' }, runner(
      'Make some money',
      'Credits are money. Spend your second click on Sure Gamble. Pay the 5 in the top left, then collect 9.',
      'play', 'sure_gamble',
    ))),
    read({ card: 'cleaver', part: 'install' }, runner(
      'Get a tool ready',
      'Sure Gamble was a one-use card. Cleaver is a program. Pay 3 credits to install it. It stays on the table, ready to use.',
      'play', 'cleaver',
    )),
    runner(
      'Find the missing agenda',
      'The Corp had too many cards and discarded it. Run Archives, the discard pile. A sideways defense card called ice guards it.',
      'run', undefined, 'archives',
    ),
    corp('rez', 'palisade'),
    read({ card: 'cleaver', part: 'break' }, runner(
      'Get past the ice',
      'The Corp turned on Palisade. It’s a barrier, the kind Cleaver can break. Use Break all for 1 credit to cancel “End the run.”',
      'dynamic-ability', 'cleaver',
    )),
    runner(
      'You’re past Palisade',
      'Palisade stays there, but it can’t stop you this time. Choose Approach Archives to see what the Corp discarded.',
      approach('archives'),
    ),
    spotlight('points', runner(
      'There it is!',
      'Steal this agenda for 1 more point. That finishes this lesson. In a standard game, you’d keep playing until someone reached 7 points.',
      access('superconducting_hub', 'steal'),
    )),
  ],
}

export const runnerTerms: Lesson = {
  seed: 'terms-22',
  steps: [
    corp('keep'),
    runner(
      'Hands are private now',
      'From now on, you only see your own hand. Keep it. Your goal is to get into R&D, the Corp’s deck, on 3 different turns.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    runner(
      'Pay for two programs',
      'Play Sure Gamble to reach 9 credits. One-use Runner cards like this are called events. They go to your discard pile, the heap.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Try a different icebreaker',
      'Cleaver breaks barriers. Unity breaks another type of ice called a code gate. Install Unity for 3 credits.',
      'play',
      'unity',
    ),
    spotlight('memory', read({ card: 'conduit', part: 'install' }, runner(
      'Install Conduit',
      'Conduit costs 4 credits. The chip below the 4 shows it uses 1 memory unit. Install it beside Unity in your rig.',
      'play',
      'conduit',
    ))),
    read({ card: 'conduit', part: 'counter' }, runner(
      '“Whenever”',
      'Conduit has two separate abilities. The first watches for any successful R&D run to end. Try it. Spend your last click on the R&D server itself.',
      'run', undefined, 'rd',
    )),
    corp('rez', 'whitespace'),
    read({ card: 'whitespace', part: 'lines' }, runner(
      'Break both lines',
      'Whitespace is a code gate. Each arrow starts an instruction, or subroutine. Unity can break both. Pay 1 credit for each.',
      'dynamic-ability',
      'unity',
    )),
    runner(
      'Look at the top card',
      'Jack out means retreat. Choose Approach R&D to get in, or breach it. You’ll access (look at) the top card.',
      approach('rd'),
    ),
    runner(
      'You know what’s coming',
      'Seamless Launch is a one-use Corp card called an operation. Leave it on top of R&D. Now you know what the Corp will draw next.',
      access('seamless_launch', 'leave'),
    ),
    read({ card: 'conduit', part: 'counter' }, runner(
      '“You may”',
      'Now that access is over, the run ends. “May” means you choose. Say Yes to put 1 virus counter on Conduit for free. Watch for the 1 on the card.',
      accept('conduit'),
    )),
    runner(
      'One breach down, two to go',
      'Choose End turn. The Corp draws a card for free each turn. You keep your rig and any unspent credits. Next turn you get 4 fresh clicks.',
      'end-turn',
    ),
    corp('play', 'superconducting_hub', 'remote1'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    spotlight('hand', runner(
      'Draw from your stack',
      'Choose Draw 1. For 1 click you move the top card of your stack (deck) into your grip (hand).',
      'draw',
    )),
    spotlight('turn', runner(
      'Earn a credit',
      'You need 2 credits to break both lines on Whitespace. Choose +1 credit to trade a click for a credit. You can repeat this action.',
      'credit',
    )),
    read({ card: 'conduit', part: 'extra' }, runner(
      'Work out X',
      'Conduit says “access X additional cards.” It has 1 counter, so X is 1. That’s the top card of R&D plus 1 more. You keep the counter. Gain 1 more credit for Unity.',
      'credit',
    )),
    read({ card: 'conduit', part: 'run' }, runner(
      'Run from Conduit',
      'The clock before the colon costs 1 click. Run from Conduit to access 2 cards. Running from R&D gets you just 1. You’re in charge now. Break both lines and take another counter.',
      'ability', 'conduit',
    )),
  ],
}
