import type { Lesson } from './lessons.ts'
import { stepsFor, access, approach, accept, read, spotlight } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

export const runnerIntro: Lesson = {
  seed: 'receipt-1211',
  steps: [
    corp('keep'),
    spotlight('hand', runner(
      'You’re the Runner',
      'Your job is to hack the Corporation and steal its secret projects, called agendas. These 5 cards are your hand (grip). Choose Keep hand. The Corp goes first.',
      'keep',
    )),
    corp('play', 'hedge_fund'),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'rd'),
    corp('end-turn'),
    spotlight('turn', read({ card: 'sure_gamble', part: 'cost' }, runner(
      'Cost first, then effect',
      'Each lit diamond is a click to spend on an action. The gold gem marks your credits (money). Select Explain to read Sure Gamble. Spend 1 click. Pay 5, then gain 9.',
      'play',
      'sure_gamble',
    ))),
    runner(
      'Run the open server',
      'You have 9 credits and 3 clicks left. A run is an attack on a Corp server. HQ holds the Corp’s hand. It’s unguarded. Select HQ to run it for 1 click.',
      'run',
      undefined,
      'hq',
    ),
    runner(
      'Get into HQ',
      'Jack out means retreat. Choose Approach HQ to get inside. That’s a breach. Here you get to access (look at) 1 random card from the Corp’s hand.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'points' }, runner(
      'Score or steal?',
      'Three hexagons mark agenda points. Steal this card to gain 2 points. “When you score” gives credits only to the Corp. In a standard game, the first to 7 points wins.',
      access('offworld_office', 'steal'),
    ))),
    read({ card: 'cleaver', part: 'install' }, runner(
      'Read the card type',
      'Sure Gamble was an event. You used it once. Cleaver says Program below the art. Install it for 1 click and 3 credits. It stays in your rig, ready to use on a run.',
      'play',
      'cleaver',
    )),
    runner(
      'What guards Archives?',
      'To win, run Archives, the Corp’s discard pile. The sideways card is ice. It’s facedown and switched off. Only the Corp can see it and decide whether to pay to turn it on.',
      'run',
      undefined,
      'archives',
    ),
    corp('rez', 'palisade'),
    read({ card: 'cleaver', part: 'break' }, runner(
      'Pay to break',
      'The Corp rezzed Palisade, a barrier. Cleaver is a fracter, the breaker for barriers. Use Break all to pay 1 credit and stop “End the run.” That instruction is a subroutine.',
      'dynamic-ability',
      'cleaver',
    )),
    runner(
      'Finish your run',
      'Breaking stops a subroutine for one encounter. Palisade stays active. You’re out of clicks, but you can finish your run. Choose Approach Archives to win this lesson.',
      approach('archives'),
    ),
  ],
}

export const runnerTerms: Lesson = {
  seed: 'terms-22',
  steps: [
    corp('keep'),
    runner(
      'Get into the Corp’s deck',
      'Breach R&D, the Corp’s deck, on 3 different turns to win. Keep this hand. You’ll try two ways to run the same server and see why one gets you more cards.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    runner(
      'Pay for two programs',
      'Play Sure Gamble to reach 9 credits. It’s a one-use card called an event. After you play it, it goes to your heap (discard pile).',
      'play',
      'sure_gamble',
    ),
    runner(
      'Try a different icebreaker',
      'Fracters like Cleaver break barriers. Decoders like Unity break code gates. You don’t know what guards R&D yet. Install Unity for 3 credits.',
      'play',
      'unity',
    ),
    spotlight('memory', read({ card: 'conduit', part: 'install' }, runner(
      'Install Conduit',
      'Read the top left. Pay 4 credits once to install Conduit. The chip below the 4 means it uses 1 memory unit. With Unity, that’s 2 of your 4 units.',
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
      'Whitespace is a code gate. Cleaver couldn’t break it, but Unity can. If both lines fire, you lose your last 2 credits and the run ends. Break both for 1 credit each.',
      'dynamic-ability',
      'unity',
    )),
    runner(
      'Look at the top card',
      'Choose Approach R&D. A basic run normally lets you access 1 card from the top of the deck. Even the Corp doesn’t see it.',
      approach('rd'),
    ),
    runner(
      'You know what’s coming',
      'Seamless Launch is an operation, a one-use Corp card. Choose Leave card. It stays on top of R&D. Now you know what the Corp will draw next.',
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
      'Your deck is called the stack. Choose Draw 1 to add its top card to your grip for 1 click. You discard down to your hand limit of 5 at turn’s end.',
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
