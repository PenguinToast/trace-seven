import type { Lesson } from './lessons.ts'
import { stepsFor, access, approach, accept, spotlight } from './lessonSteps.ts'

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
    spotlight('turn', runner(
      'Your first action',
      'Each filled diamond is a click you can spend on an action. The gold gem marks your money, called credits. Play Sure Gamble for 1 click and 5 credits to gain 9.',
      'play',
      'sure_gamble',
    )),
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
    spotlight('points', runner(
      'Steal Offworld Office',
      'An agenda! Choose Steal agenda for 2 agenda points (AP). Only the Corp can score it for the 7-credit bonus. In a standard game, the first to 7 AP wins.',
      access('offworld_office', 'steal'),
    )),
    runner(
      'Install a tool for the next run',
      'You have 2 AP. To finish, get into Archives, the Corp’s discard pile. Install the icebreaker Cleaver for 1 click and 3 credits. It stays in your rig, your area of the board.',
      'play',
      'cleaver',
    ),
    runner(
      'What guards Archives?',
      'The sideways card is a defense called ice. It’s facedown and switched off. Only the Corp can read it. Run Archives. The Corp can pay to turn it on or let you pass.',
      'run',
      undefined,
      'archives',
    ),
    corp('rez', 'palisade'),
    runner(
      'Break “End the run”',
      'The Corp paid 3 credits to rez Palisade. It’s now faceup and active. Cleaver breaks barriers like this one. Use Break all to cancel its instruction (subroutine) for 1 credit.',
      'dynamic-ability',
      'cleaver',
    ),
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
      'R&D holds the Corp’s deck. Breach it on 3 different turns to win this lesson. Keep this hand. Conduit lets you see deeper into the deck each time.',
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
    spotlight('memory', runner(
      'How much room is left?',
      'Unity uses 1 of your 4 memory units (MU). Select the 1/4 chip for details. Install Conduit for 4 credits. These two programs use 2 MU together.',
      'play',
      'conduit',
    )),
    runner(
      'Run from Conduit',
      'Select Conduit in your rig. Its ability spends your last click to run R&D. Each virus counter on Conduit lets you access 1 extra card on runs you start this way.',
      'ability',
      'conduit',
    ),
    corp('rez', 'whitespace'),
    runner(
      'Read the ice from top to bottom',
      'Here’s Whitespace again. This time you have a decoder. If both lines fire, you lose your last 2 credits and the run ends. Break both for 1 credit each.',
      'dynamic-ability',
      'unity',
    ),
    runner(
      'Look at the top card',
      'Choose Approach R&D. Conduit has no counters yet, so you get to see 1 card from the top of the deck. Even the Corp doesn’t see it.',
      approach('rd'),
    ),
    runner(
      'You know what’s coming',
      'Seamless Launch is an operation, a one-use Corp card. Choose Leave card. It stays on top of R&D. Now you know what the Corp will draw next.',
      access('seamless_launch', 'leave'),
    ),
    runner(
      'Save a counter for next time',
      'The run succeeded. Choose Yes to add a virus counter. Next turn, run from Conduit to access 2 cards. Selecting the R&D server directly still gives you just 1.',
      accept('conduit'),
    ),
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
    runner(
      'Take over the next two runs',
      'Choose +1 credit again. Then you’re in charge. Run from Conduit, break both lines and add a counter. Next turn, earn 2 credits and repeat. Select Hint for help.',
      'credit',
    ),
  ],
}
