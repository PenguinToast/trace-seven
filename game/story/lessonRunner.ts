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
      'Iara’s opening hand',
      'You’re Iara, the Runner. Beto called for help. The Corp has a recording. Keep these five cards and watch the Corp take the first turn.',
      action('keep'),
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'hedge_fund'),
    corp('play', 'tithe', 'rd'),
    corp('end-turn'),
    learn(
      'Fund your first run',
      'You get four actions, called clicks, per turn. Use ⓘ or View full card to read Sure Gamble. Play it from your hand to pay 5 credits and get 9 back.',
      action('play', 'sure_gamble'),
    ),
    learn(
      'Find Beto’s call ID',
      'Start at HQ, the Corp’s hand. Nothing guards it. Select the server on the table to spend one click on a run.',
      action('run', undefined, 'hq'),
    ),
    learn(
      'Reach HQ',
      'Here you could jack out to end the run. Continue to breach HQ and access a random card from the Corp’s hand. Continuing costs no clicks.',
      approach('hq'),
    ),
    learn(
      'Steal your first agenda',
      'The Corp scores agendas. You steal them. Normally, the first side to reach 7 agenda points wins. Steal Offworld Office for your first 2 points.',
      access('offworld_office', 'Steal'),
    ),
    learn(
      'Prepare for ice',
      'The call ID leads to Archives. The facedown card guarding that server is ice. Install Cleaver for 3 credits. It stays in your rig to break barriers.',
      action('play', 'cleaver'),
    ),
    learn(
      'Run Archives',
      'Archives holds the Corp’s discards. Use your last click to run it. As you approach the ice, the Corp can pay to turn it on. That’s called rezzing.',
      action('run', undefined, 'archives'),
    ),
    corp('rez', 'palisade'),
    learn(
      'Break the barrier',
      'Palisade has one instruction, called a subroutine. It ends your run. Cleaver matches the ice type and beats its strength, so Break all costs just 1 credit.',
      action('dynamic-ability', 'cleaver'),
    ),
    learn(
      'Play the recording',
      'You’re past Palisade. Its subroutine will work again next time. You can also win by completing your mission. Continue to breach Archives and hear Beto’s call.',
      approach('archives'),
    ),
  ],
}

export const runnerTerms: Lesson = {
  seed: openingDeals[2],
  steps: [
    corp('keep'),
    learn(
      'Reach the voice',
      'Can you reach the voice from Beto’s call again? Breach R&D, the Corp’s deck, on three different turns. Keep this hand for Unity and Conduit.',
      action('keep'),
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'hq'),
    corp('play', 'bran_1_0', 'new'),
    corp('end-turn'),
    learn(
      'Plan your spending',
      'Play Sure Gamble. Of the 9 credits you’ll have, spend 7 on two programs and save 2 to get past the ice.',
      action('play', 'sure_gamble'),
    ),
    learn(
      'Match the ice type',
      'Install Unity. It’s a decoder for code gates. Cleaver is a fracter for barriers. The third common type, a sentry, takes a killer such as Carmen.',
      action('play', 'unity'),
    ),
    learn(
      'Build your rig',
      'Your installed cards form your rig. Programs use memory. You have room for Conduit, a virus that lets you look deeper into R&D.',
      action('play', 'conduit'),
    ),
    learn(
      'Run with Conduit',
      'Use Conduit in your rig to spend your last click on a run against R&D. With no virus counters yet, you’ll access just the top card.',
      action('ability', 'conduit'),
    ),
    corp('rez', 'whitespace'),
    learn(
      'Spend the last 2 credits',
      'Whitespace is a code gate. Its first subroutine takes 3 credits. The second can end the run. Unity can break both for 1 credit each. Choose Break all.',
      action('dynamic-ability', 'unity'),
    ),
    learn(
      'Reach the deck',
      'Continue to R&D. You might find an agenda before the Corp draws it. Even if you don’t, this breach counts toward your objective.',
      approach('rd'),
    ),
    learn(
      'See what’s coming',
      'Leave Seamless Launch on top. The Corp will draw it next turn. It can speed up scoring an agenda, so watch for a card going into a remote server.',
      access('seamless_launch', 'Leave'),
    ),
    learn(
      'Add a counter',
      'Choose Yes. The next time you run using Conduit, this virus counter gives you a second card to access. A basic run on R&D won’t give you that extra card.',
      (v) =>
        v.prompt?.includes('Add a virus to Conduit') ? v.actions.find((a) => a.label === 'Yes') : undefined,
    ),
    learn(
      'End your turn',
      'That’s one of the three breaches you need. End your turn. The Corp draws a card automatically. You’ll get four fresh clicks and keep your rig.',
      action('end-turn'),
    ),
    corp('play', 'superconducting_hub', 'remote1'),
    corp('credit'),
    corp('credit'),
    corp('end-turn'),
    learn(
      'Draw a card',
      'There’s a new facedown card in the remote. It could be an agenda. Draw a card for one click. At the end of your turn you usually discard down to five.',
      action('draw'),
    ),
    learn(
      'Rebuild your funds',
      'You’re out of money. Spend a click to gain 1 credit. This basic action is always available on your turn while you have clicks.',
      action('credit'),
    ),
    learn(
      'Take it from here',
      'Gain 1 more credit. Then you’re in control. Use Conduit with your last click and add a counter. Next turn, earn 2 credits and run R&D again.',
      action('credit'),
    ),
  ],
}
