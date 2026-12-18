/**
 * The first actual access other than Flagship spends the limit. Hosting the
 * grid removes it, trash keeps it in effect, and HQ never limits Archives.
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Flagship', format: 'open', side: 'corp', identity: 'weyland_consortium_built_to_last',
  cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    flyswatter: 3, hedge_fund: 3, csr_campaign: 3, palisade: 3, lamplighter: 3, tithe: 3, whitespace: 3,
    regolith_mining_license: 3, mahkota_langit_grid: 3, b_1001: 3, flagship: 3, petty_cash: 2,
  },
}
const runner = (archives: boolean): Deck => ({
  name: 'Hosting', format: 'open', side: 'runner', identity: 'zahya_sadeghi_versatile_smuggler',
  cards: Object.fromEntries([
    'cupellation', 'docklands_pass', 'devadatta_drone', 'afterimage', 'always_have_a_backup_plan',
    'backstitching', 'baker', 'blueberry_diesel', 'borrowed_goods', 'bravado', 'bukhgalter', 'carmen',
    'carpe_diem', 'cats_cradle', archives ? 'heliamphora' : 'clean_getaway',
  ].map(id => [id, 3])),
})
const corpAgendas = ['send_a_message', 'offworld_office', 'orbital_superiority', 'superconducting_hub']
type Plan = { server: 'hq' | 'rd'; play: 'host' | 'hostSecond' | 'leave' | 'trash' }
  | { server: 'archives'; play: 'host' | 'decline' }
export const plans: Plan[] = [
  { server: 'hq', play: 'host' }, { server: 'hq', play: 'hostSecond' }, { server: 'hq', play: 'leave' },
  { server: 'rd', play: 'host' }, { server: 'rd', play: 'hostSecond' }, { server: 'rd', play: 'leave' },
  { server: 'rd', play: 'trash' },
  { server: 'archives', play: 'host' }, { server: 'archives', play: 'decline' },
]

export function probe({ server, play }: Plan) {
  const archives = server === 'archives'
  const pair: [Deck, Deck] = [corp, runner(archives)]
  if (!canPair(...pair) || validate(corp).length || validate(pair[1]).length)
    throw Error('Invalid Flagship registrations')
  const spec = { seed: 'flag-host', index: 14, mode: 'policy' as const, limit: 90 }
  const setup = archives ? ['heliamphora', server]
    : ['cupellation', server === 'hq' ? 'docklands_pass' : 'devadatta_drone', 'credit', server]
  const picks: number[] = []
  let installed = false, accessed = 0
  const game = trace(pair, spec, ({ phase, actions, focus, side }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const rez = actions.findIndex(a => a.kind === 'rez' && a.id === 'flagship')
    let i: number
    if (phase === 'access') accessed++
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (rez >= 0) i = rez
    else if (phase === 'action' && side === 'corp') {
      i = installed ? find(archives ? 'draw' : 'credit')
        : actions.findIndex(a => a.kind === 'play' && a.id === 'flagship' && a.server === (archives ? 'hq' : server))
      installed = true
    } else if (phase === 'action') {
      const next = setup.shift()
      i = next === 'credit' ? find('credit') : next === server ? actions.findIndex(a => a.kind === 'run' && a.server === server)
        : actions.findIndex(a => a.kind === 'play' && a.id === next)
    } else if (phase === 'choice') {
      const purpose = actions[0].pickPurpose
      if (purpose === 'access') i = play === 'hostSecond' ? actions.length - 1 : 0
      else if (purpose === 'discard') i = actions.findIndex(a => a.id && !corpAgendas.includes(a.id))
      else if (purpose === 'replace') i = actions.findIndex(a => a.mode === 'decline')
      else if (focus?.id === 'devadatta_drone') i = actions.findIndex(a => a.mode === 1)
      else i = actions.findIndex(a => a.answer === (focus?.id !== 'heliamphora' || play === 'host'))
    } else if (phase === 'access') {
      if (focus?.id === 'flagship' && !archives)
        i = actions.findIndex(a => play === 'trash' || play === 'leave' ? a.access === play : a.pickPurpose === 'host')
      else i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    } else i = find('continue')
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (setup.length || row.type !== 'step' || row.phase !== 'response') continue
    const expected = archives ? (play === 'host' ? 1 : 2) : (play === 'host' || play === 'hostSecond' ? 3 : 2)
    if (accessed !== expected) throw Error('Unexpected Flagship access count ' + accessed)
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from Flagship breach')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
