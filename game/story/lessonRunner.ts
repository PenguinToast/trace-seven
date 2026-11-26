import type { Lesson } from './lessons.ts'
import { openingDeals } from './index.ts'
import type { Action } from '../types.ts'

type Step = Lesson['steps'][number]
type Pick = Step['pick']

// Select the live option, never a menu index or a captured private card handle.
function action(kind: Action['kind'], id?: string, server?: string): Pick {
  return (v) =>
    v.actions.find((a) => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
}
function access(id: string, label: string): Pick {
  return (v) =>
    v.phase === 'access' && v.focus?.id === id ? v.actions.find((a) => a.label.startsWith(label)) : undefined
}
const corp = (kind: string, id?: string, server?: string): Step => {
  const find = action(kind, id, server)
  return { pick: (v) => (v.side === 'corp' ? find(v) : undefined) }
}
const learn = (title: string, text: string, find: Pick): Step => ({
  title,
  text,
  pick: (v) => (v.side === 'runner' ? find(v) : undefined),
})
const approach =
  (server: string): Pick =>
  (v) =>
    v.phase === 'movement' && v.run?.server === server ? action('continue')(v) : undefined

export const runnerIntro: Lesson = {
  seed: openingDeals[1],
  steps: [
    corp('keep'),
    learn(
      'Keep your first hand',
      'To win here, get into HQ, then Archives. Your hand is the grip. You can redraw it once (a mulligan). Choose Keep hand and watch the Corp go first.',
      action('keep'),
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'rd'),
    corp('end-turn'),
    learn(
      'Spend a click to earn money',
      'Each ◆ is a click, one action. Use ⓘ to read Sure Gamble or select the card to play it. Spend 1 of your 4 clicks and 5 credits (₡) to get 9 credits.',
      action('play', 'sure_gamble'),
    ),
    learn(
      'Run an unguarded server',
      'You have 9 credits and 3 clicks left. One-use events go to your heap (discard pile). Select HQ, the Corp’s hand, to attack it for 1 click. That’s a run.',
      action('run', undefined, 'hq'),
    ),
    learn(
      'Get into HQ',
      'Jack out means retreat. Choose Approach HQ to get inside. That’s a breach. You’ll access a card, meaning you’ll see and act on it. HQ gives you one at random.',
      approach('hq'),
    ),
    learn(
      'Steal 2 agenda points',
      'The Corp scores agendas. You steal them. Choose Steal agenda to put Offworld Office in your score area for 2 agenda points (AP). Usually the first to 7 wins.',
      access('offworld_office', 'Steal'),
    ),
    learn(
      'Equip an icebreaker',
      'You have 2 of 7 points. Ice guards Archives. Install Cleaver for 1 click and 3 credits to get past it. The cards you install stay on the table in your rig.',
      action('play', 'cleaver'),
    ),
    learn(
      'Run the discard pile',
      'Archives holds the Corp’s discarded cards. Spend your last click to run it. Watch the facedown ice. The Corp can pay to turn it on, or rez it.',
      action('run', undefined, 'archives'),
    ),
    corp('rez', 'palisade'),
    learn(
      'Break the barrier',
      'Palisade is a barrier. Its one instruction (subroutine) ends your run. Cleaver breaks barriers and is strong enough (3 against 2). Use Break all for 1 credit.',
      action('dynamic-ability', 'cleaver'),
    ),
    learn(
      'Finish the run',
      'You’re past the ice. Its subroutine will work again next time. Choose Approach Archives. Even getting into an empty server counts for this lesson.',
      approach('archives'),
    ),
  ],
}

export const runnerTerms: Lesson = {
  seed: openingDeals[2],
  steps: [
    corp('keep'),
    learn(
      'A new goal in R&D',
      'To win here, breach R&D, the Corp’s deck, on 3 different turns. Each time you’ll see the top card. Keep this hand for Unity and Conduit.',
      action('keep'),
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    learn(
      'Budget for a run',
      'Play Sure Gamble to go from 5 credits to 9. You’ll spend 7 to install two programs. Save the other 2 to get through the ice.',
      action('play', 'sure_gamble'),
    ),
    learn(
      'Pick the right breaker',
      'Fracters like Cleaver break barriers. Killers break sentries. Install Unity, a decoder, for 3 credits. It breaks code gates.',
      action('play', 'unity'),
    ),
    learn(
      'Check your memory',
      'Unity uses 1 of your 4 memory units (MU). Memory limits how many programs fit in your rig. Install Conduit for 4 credits and 1 more MU.',
      action('play', 'conduit'),
    ),
    learn(
      'Run from a card',
      'Use Conduit in your rig. The ◆ on its ability means it costs a click. It starts a run on R&D and lets you see an extra card for each virus counter on it.',
      action('ability', 'conduit'),
    ),
    corp('rez', 'whitespace'),
    learn(
      'Break two subroutines',
      'Read Whitespace from top to bottom. It would take your last 2 credits, then end the run. Unity matches this code gate. Use Break all for 1 credit per line.',
      action('dynamic-ability', 'unity'),
    ),
    learn(
      'Reach the top card',
      'Choose Approach R&D. You get to see the card the Corp would draw next. Conduit has no counters yet, so you’ll see just one card.',
      approach('rd'),
    ),
    learn(
      'Learn the Corp’s plan',
      'Seamless Launch is an operation, a one-use Corp card. It helps the Corp score faster. Choose Leave card. It stays on top of R&D.',
      access('seamless_launch', 'Leave'),
    ),
    learn(
      'Add a virus counter',
      'Choose Yes. That puts a virus counter on Conduit. Next time, start the run from Conduit to see 2 cards. Running from the R&D server itself still gives you just 1.',
      (v) =>
        v.prompt?.includes('Add a virus to Conduit') ? v.actions.find((a) => a.label === 'Yes') : undefined,
    ),
    learn(
      'Pass the turn',
      'That’s 1 of 3 breaches. Choose End turn. The Corp draws a card for free. You keep your rig and any credits you’ve saved. Next turn you get 4 fresh clicks.',
      action('end-turn'),
    ),
    corp('play', 'superconducting_hub', 'remote1'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    learn(
      'Draw from your stack',
      'Your deck is the stack. Spend 1 click on Draw 1 to move its top card into your grip. You can hold more than 5 cards, then discard down to 5 at turn’s end.',
      action('draw'),
    ),
    learn(
      'Earn a credit',
      'You have 3 clicks and no credits. Choose +1 credit. You can repeat this basic action as long as you have clicks to spend.',
      action('credit'),
    ),
    learn(
      'Plan your next two runs',
      'Take 1 more credit. Then you choose your moves. Use Conduit, break the ice, and add a counter. Next turn, earn 2 credits and do it again. Try Hint for advice.',
      action('credit'),
    ),
  ],
}
