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
      'Play for points',
      'This time, race the Corp for agendas. With these smaller starter decks the first to 6 agenda points wins. Standard games go to 7. Choose Keep hand.',
      'keep',
    ),
    corp('play', 'hedge_fund'),
    corp('play', 'palisade', 'new'),
    corp('play', 'nico_campaign', 'remote1'),
    corp('rez', 'nico_campaign'),
    corp('end-turn'),
    runner(
      'Fund your first turn',
      'The Corp built Server 1. Numbered servers are called remotes. The Corp can put an agenda there to score it. Play Sure Gamble so you’ll have 9 credits.',
      'play',
      'sure_gamble',
    ),
    runner(
      'Scout the remote',
      'Server 1 holds Nico Campaign. It’s an asset that pays the Corp 3 credits each turn. Run Server 1 to find out what ice protects it.',
      'run',
      undefined,
      'remote1',
    ),
    corp('rez', 'palisade'),
    runner(
      'Let the ice stop you',
      'The Corp paid 3 credits to rez Palisade. Let its subroutine fire. That ends this run. You still have 2 clicks to spend this turn.',
      'continue',
    ),
    runner(
      'Bring the right breaker',
      'Now you know the ice is a barrier. Install Cleaver for 3 credits. It’s a fracter, a program that can break barrier subroutines.',
      'play',
      'cleaver',
    ),
    runner(
      'Run the same server again',
      'Spend your last click on Server 1. You have 6 credits. Budget 3 to pass Palisade and 2 to trash Nico Campaign.',
      'run',
      undefined,
      'remote1',
    ),
    runner(
      'Match the ice’s strength',
      'On a remote, Palisade has 4 strength. Cleaver has 3. Break all pays 2 credits to boost Cleaver to 4 for this encounter, then 1 to break the subroutine.',
      'dynamic-ability',
      'cleaver',
    ),
    runner(
      'Reach the asset',
      'Choose Approach Server 1. You’ll access the card inside. Palisade stays on guard, so getting through it will cost you 3 again next time.',
      'continue',
    ),
    {
      title: 'Cut off the Corp’s income',
      text: 'Assets don’t give you points. Pay the 2-credit trash cost to send Nico Campaign to Archives. The Corp loses all 9 credits left on it.',
      pick: (v) =>
        v.side === 'runner' && v.phase === 'access' && v.focus?.id === 'nico_campaign'
          ? v.actions.find((a) => a.label.startsWith('Trash'))
          : undefined,
    },
    runner(
      'Watch for a new card',
      'End your turn. The Corp can reuse the empty space behind Palisade. Watch for advancement counters. The Corp needs them to score an agenda.',
      'end-turn',
    ),
    corp('play', 'whitespace', 'hq'),
    corp('play', 'offworld_office', 'remote1'),
    corp('advance', 'offworld_office'),
    corp('end-turn'),
    runner(
      'Agenda or ambush?',
      'The Corp advanced the hidden card once. It could be an agenda or a trap like Urtica Cipher, which would deal 3 damage here. Install Telework Contract for 1 credit.',
      'play',
      'telework_contract',
    ),
    runner(
      'Prepare for damage',
      'Take 3 credits from Telework. Damage costs 1 random card per point. Too few and you lose. Then it’s up to you. Draw to 3 cards and risk Server 1, or run R&D.',
      'ability',
      'telework_contract',
    ),
  ],
}
