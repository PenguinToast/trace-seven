import type { Side } from '../types.ts'
import type { Lesson } from './lessons.ts'

type Step = Lesson['steps'][number]
const pick =
  (side: Side, kind: string, id?: string, server?: string): Step['pick'] =>
  (v) =>
    v.side === side
      ? v.actions.find((a) => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
      : undefined
const corp = (kind: string, id?: string, server?: string): Step => ({
  pick: pick('corp', kind, id, server),
})
const runner = (title: string, text: string, kind: string, id?: string, server?: string): Step => ({
  title,
  text,
  pick: pick('runner', kind, id, server),
})

// Two runs on the same remote. The first reveals the ice. The second
// denies three payouts. The player decides what to do about the next install.
export const runnerGame: Lesson = {
  seed: 'remote-3937',
  steps: [
    corp('keep'),
    runner(
      'Race to 6 points',
      'You steal agendas. The Corp scores them. With these smaller starter decks, you need 6 agenda points to win. Normally you need 7. Keep these five cards. The Corp goes first.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'new'),
    corp('play', 'nico_campaign', 'remote1'),
    corp('rez', 'nico_campaign'),
    corp('end-turn'),
    runner(
      'Get ready to spend',
      'You get four actions, called clicks, each turn. Spend your first on Sure Gamble. Pay 5 credits and get 9 back.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Test Server 1',
      'The Corp built a remote server for Nico Campaign. That asset will pay the Corp 3 credits each turn. Run there to see what the facedown ice does.',
      'run',
      undefined,
      'remote1',
    ),
    corp('rez', 'palisade'),
    runner(
      'Let it stop you',
      'The Corp paid 3 credits to activate, or rez, Palisade. Its one subroutine ends the run. Let it fire. You’ll still have two clicks.',
      'continue',
    ),
    runner(
      'Bring the right breaker',
      'Palisade is a barrier. Install Cleaver, a fracter that can break barrier subroutines. It costs 3 credits and stays in your rig.',
      'play',
      'cleaver',
    ),
    runner(
      'Go back in',
      'Run Server 1 with your last click. This time you have Cleaver and 6 credits. Keep 2 for trashing Nico Campaign.',
      'run',
      undefined,
      'remote1',
    ),
    runner(
      'Match strength first',
      'Palisade has 4 strength on a remote. Cleaver has 3. Break all spends 2 credits to raise Cleaver to 4 for this encounter and 1 to break the subroutine.',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Reach the asset',
      'Palisade stays in place. You’ll have to deal with it again next run. Continue to breach the server and access Nico Campaign.',
      'continue',
    ),
    {
      title: 'Cut off their income',
      text: 'Pay the 2-credit trash cost to send Nico Campaign to Archives, the Corp’s discard pile. It costs no extra click and denies the Corp all 9 credits on the card.',
      pick: (v) =>
        v.side === 'runner' && v.phase === 'access' && v.focus?.id === 'nico_campaign'
          ? v.actions.find((a) => a.label.startsWith('Trash'))
          : undefined,
    },
    runner(
      'Watch the empty remote',
      'End your turn. The Corp can put another card behind that same barrier. Watch for an advancement counter. Agendas need them before the Corp can score.',
      'end-turn',
    ),
    corp('play', 'whitespace', 'hq'),
    corp('play', 'offworld_office', 'remote1'),
    corp('advance', 'offworld_office'),
    corp('end-turn'),
    runner(
      'Agenda or ambush?',
      'The Corp advanced the card in Server 1 once. It could score next turn. There’s a risk, too. An Urtica Cipher with one counter deals 3 damage. Install Telework Contract.',
      'play',
      'telework_contract',
    ),
    runner(
      'Your call',
      'Take 3 credits. Then you choose. You need a card in hand per point of damage to survive. Draw to 3 before trying Server 1, or run R&D, the unguarded Corp deck.',
      'ability',
      'telework_contract',
    ),
  ],
}
