/** A single Hákarl hit triggers both identities during the Runner's turn.
 * Follow the sabotage into HQ and back to the interrupted encounter. */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const ice = 'hakarl_1_0', esa = 'esa_afontov_eco_insurrectionist'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const pair: [Deck, Deck] = [
  { name: 'Core damage', identity: 'au_co_the_gold_standard_in_clones', side: 'corp', format: 'open',
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      ...triples(ice, 'flyswatter', 'hedge_fund', 'csr_campaign', 'palisade', 'lamplighter', 'tithe',
        'whitespace', 'regolith_mining_license', 'mahkota_langit_grid', 'b_1001'), petty_cash: 2,
    } },
  { name: 'Recovery', identity: esa, side: 'runner', format: 'open',
    cards: triples('stick_and_poke', 'chisel', 'capybara', 'physarum_entangler', 'sure_gamble',
      'daily_casts', 'fermenter', 'buzzsaw', 'cleaver', 'carnivore', 'devil_charm', 'banner',
      'hush', 'demolisher', 'botulus') },
]

function probe({ draw }: { draw: boolean }) {
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid core damage registrations')
  const spec = { seed: 'core-receipt', index: 6, mode: 'policy' as const, limit: 68 }
  const picks: number[] = []
  let asked = false, sabotage = 0
  const prefix = trace(pair, spec, ({ actions, phase, focus, side, corp, runner }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    let i = -1
    if (phase === 'action' && side === 'corp' && corp.clicks === 3) i = find('play', ice, 'hq')
    else if (phase === 'action' && side === 'runner' && runner.clicks === 4) i = find('run', undefined, 'hq')
    else if (side === 'corp' && find('rez', ice) >= 0) i = find('rez', ice)
    else if (phase === 'choice' && focus?.id === esa) {
      if (asked) throw Error('Repeated first core damage')
      asked = true
      i = actions.findIndex(a => a.answer === draw)
    } else if (asked && phase === 'choice' && side === 'corp') {
      sabotage++
      i = find('select')
    } else for (const kind of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if ((i = find(kind)) >= 0) break
    picks.push(i)
    return i
  })
  for (const row of prefix) {
    if (row.type !== 'step' || !asked || row.phase !== 'response') continue
    if (sabotage !== (draw ? 2 : 0)) throw Error('Wrong sabotage after core damage')
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from core damage')
}

export const check = reactionCases([{ draw: false }, { draw: true }], probe)
if (import.meta.main) runCases(check)
