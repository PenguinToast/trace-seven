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
      'Start as the Runner',
      'The five cards fanned out on the table are yours. Choose Keep hand to start with them. The Corp goes first. Its hand is usually secret. Here you can peek at its two agendas.',
      'keep',
    )),
    corp('credit'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    corp('select', 'superconducting_hub'),
    spotlight('clicks', runner(
      'Where did the agendas go?',
      'The Corp discarded one agenda. The other is in HQ, its hand. Your 4 lit diamonds are actions called clicks. Spend one to attack HQ. That’s a run.',
      'run', undefined, 'hq',
    )),
    runner(
      'Which card will you get?',
      'Nothing guards HQ. Choose Approach HQ to get in and see one card at random. This is called access. Seeing the Corp’s hand in this lesson doesn’t let you pick.',
      approach('hq'),
    ),
    spotlight('points', read({ card: 'offworld_office', part: 'points' }, runner(
      'You found Offworld Office',
      'Steal it. The 2 on the left goes on your score bar. “When you score” pays the Corp 7 credits (money) only if they finish the project.',
      access('offworld_office', 'steal'),
    ))),
    spotlight('credits', read({ card: 'sure_gamble', part: 'cost' }, runner(
      'Fund your next attack',
      'You have 2 of 7 points. Spend your second click on Sure Gamble, a one-use event. Pay the top-left 5 in credits, then collect 9. You come out 4 ahead.',
      'play', 'sure_gamble',
    ))),
    read({ card: 'cleaver', part: 'install' }, runner(
      'Prepare for a defense',
      'Spend click 3 and 3 credits to install Cleaver. Programs stay in your play area, the rig. Fracter tells you it can break through a defense called a barrier.',
      'play', 'cleaver',
    )),
    runner(
      'Find the missing agenda',
      'Even discarded agendas are worth points. Spend your last click to run Archives, the Corp’s discard pile. The sideways card is ice, a defense the Corp can pay to turn on.',
      'run', undefined, 'archives',
    ),
    corp('rez', 'palisade'),
    read({ card: 'cleaver', part: 'break' }, runner(
      'Cancel “End the run”',
      'Your breaker must match or beat the ice’s strength. Cleaver has 3 to Palisade’s 2. Pay 1 credit to break this barrier’s only instruction, called a subroutine. No click needed.',
      'dynamic-ability', 'cleaver',
    )),
    runner(
      'You’re past Palisade',
      'Breaking a subroutine cancels it this time. The ice stays. Choose Approach Archives. Here you get to see every discarded card.',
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
      'Hands are private now',
      'You’re the Runner again. The Corp’s hand is hidden. Hunt for agendas in R&D, the Corp’s deck. Get in on 3 different turns to win this lesson. Keep your hand.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    runner(
      'Fund your first run',
      'You have 4 clicks. Play Sure Gamble with the first to reach 9 credits. After you use an event like this, it goes to your discard pile, the heap.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Try a different icebreaker',
      'Different ice calls for different tools. Cleaver breaks barriers. Unity breaks code gates like Whitespace. Install Unity for 3 credits. You’ll have 6 left.',
      'play',
      'unity',
    ),
    spotlight('memory', read({ card: 'conduit', part: 'install' }, runner(
      'Install Conduit',
      'Conduit lets you see more cards in R&D. Pay 4 credits to install it beside Unity in your rig. Together they use 2 of your 4 memory units.',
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
      'Last lesson, this code gate stopped the Runner. Each arrow marks a subroutine. Use Break all on Unity. Your last 2 credits cancel both.',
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
      'The Runner gets no free draw. Choose Draw 1 to spend a click. The top card of your deck (stack) goes into your hand (grip).',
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
      'The clock before the colon costs 1 click. Select Conduit for 2 cards. R&D alone gives you 1. You choose your moves now. Break both lines and take a counter. Try for 3 cards next turn.',
      'ability', 'conduit',
    )),
  ],
}
