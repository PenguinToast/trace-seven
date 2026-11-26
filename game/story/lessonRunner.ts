import { openingDeals } from './index.ts'
import type { Lesson } from './lessons.ts'
import { stepsFor, access, approach, accept } from './lessonSteps.ts'

const { teach: runner, opponent: corp } = stepsFor('runner')

export const runnerIntro: Lesson = {
  seed: openingDeals[1],
  steps: [
    corp('keep'),
    runner(
      'Keep your first hand',
      'You’re the Runner. Get into HQ, then Archives, to win here. Your hand is called your grip. You can redraw it once (a mulligan). Choose Keep hand. The Corp goes first.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'rd'),
    corp('end-turn'),
    runner(
      'Spend a click to earn money',
      'Each ◆ is a click. You have 4 to spend on actions. Use ⓘ to read Sure Gamble or select it to play. Spend 1 click and 5 credits (₡) to get 9 credits.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Find the open server',
      'Sure Gamble was a one-use event. It went to your heap (discard pile). The sideways cards are defenses called ice. HQ has none. Select HQ to attack it for 1 click. That’s a run.',
      'run',
      undefined,
      'hq',
    ),
    runner(
      'Get into HQ',
      'Jack out means retreat. Choose Approach HQ to get inside and look at cards. That’s a breach. Here you’ll access 1 random card from HQ, the Corp’s hand.',
      approach('hq'),
    ),
    runner(
      'Steal your first agenda',
      'You found Offworld Office! The Corp scores agendas. You steal them. Choose Steal agenda to put it in your score area for 2 agenda points (AP). Normally the first to 7 wins.',
      access('offworld_office', 'steal'),
    ),
    runner(
      'Equip an icebreaker',
      'Ice guards Archives, the Corp’s discard pile. Install Cleaver for 1 click and 3 credits. It’s an icebreaker, a program that stays on the board in your rig, ready to use.',
      'play',
      'cleaver',
    ),
    runner(
      'Watch the facedown ice',
      'Only the Corp can read this ice. Run Archives. As you approach, the Corp can pay to rez the ice (turn it faceup and activate it). If it stays facedown, you pass.',
      'run',
      undefined,
      'archives',
    ),
    corp('rez', 'palisade'),
    runner(
      'Break “End the run”',
      'The Corp paid 3 credits to rez Palisade, a barrier. Cleaver breaks barriers and is strong enough (3 against 2). Choose Break all for 1 credit to cancel Palisade’s instruction (subroutine).',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Finish the run',
      'Breaking works for one encounter. Palisade stays rezzed and can stop you next time. You’re out of clicks, but you can still finish this run. Choose Approach Archives to win here.',
      approach('archives'),
    ),
  ],
}

export const runnerTerms: Lesson = {
  seed: openingDeals[2],
  steps: [
    corp('keep'),
    runner(
      'Breach R&D on 3 turns',
      'R&D is the Corp’s deck. Get in on 3 different turns to win here. Keep this hand. You’ll use Unity to get past ice and Conduit to see more cards.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    runner(
      'Budget for a run',
      'Play Sure Gamble to go from 5 credits to 9. You’ll spend 7 to install two programs. Keep the other 2 for the ice guarding R&D.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Match the breaker to the ice',
      'Fracters like Cleaver break barriers. Killers break sentries. Decoders break code gates. The ice is still facedown, so you don’t know its type yet. Try Unity, a decoder. Install it for 3 credits.',
      'play',
      'unity',
    ),
    runner(
      'Check your memory',
      'Unity uses 1 of your 4 memory units (MU). Programs take up memory while installed. Install Conduit for 4 credits. It takes 1 more MU, leaving 2 free.',
      'play',
      'conduit',
    ),
    runner(
      'Start a run from Conduit',
      'Select Conduit in your rig. Its ◆ ability spends your last click to run R&D. Each virus counter on Conduit will let you access 1 extra card this way.',
      'ability',
      'conduit',
    ),
    corp('rez', 'whitespace'),
    runner(
      'Read the ice from top to bottom',
      'The Corp rezzed Whitespace, a code gate. Unbroken subroutines fire in order. You’d lose your last 2 credits, then the run would end. Use Unity’s Break all for 1 credit per line.',
      'dynamic-ability',
      'unity',
    ),
    runner(
      'Reach the top card',
      'Choose Approach R&D. Conduit has no counters yet, so you’ll see just the top card. Even the Corp doesn’t get to see it.',
      approach('rd'),
    ),
    runner(
      'Leave it on top',
      'Seamless Launch is an operation, a one-use Corp card. Choose Leave card. It stays on top of R&D. You now know what the Corp will draw next.',
      access('seamless_launch', 'leave'),
    ),
    runner(
      'Add a virus counter',
      'The run succeeded. Choose Yes to put a virus counter on Conduit. Next time, select Conduit to access 2 cards. Starting the run from the R&D server itself still gives you just 1.',
      accept('conduit'),
    ),
    runner(
      'Pass the turn',
      'That’s 1 of 3 breaches. Choose End turn. The Corp draws a card for free. You keep your rig and any credits you save. Next turn you get 4 fresh clicks.',
      'end-turn',
    ),
    corp('play', 'superconducting_hub', 'remote1'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    runner(
      'Draw from your stack',
      'Your deck is the stack. Use Draw 1 to move its top card to your grip for 1 click. If you end your turn with more than 5 cards, you discard the extras.',
      'draw',
    ),
    runner(
      'Earn a credit',
      'You have 3 clicks and no credits. Choose +1 credit. You can repeat this basic action for 1 click each time.',
      'credit',
    ),
    runner(
      'Plan your next two runs',
      'Gain 1 more credit. Then you choose your moves. Use your last click on Conduit and break both lines. Add another counter and try again next turn. Select Hint for advice.',
      'credit',
    ),
  ],
}
