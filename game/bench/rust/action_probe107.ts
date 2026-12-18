/** Paid announcements, their eventual play, and the completed action.
 * All branches use fixed shuffles of validated Open registrations. */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const seed = 'action-listeners'
const worker = 'wage_workers', hedge = 'hedge_fund'
const mirror = 'mirrormorph_endless_iteration', nuvem = 'nuvem_sa_law_of_the_land'
const nebula = 'nebula_talent_management_making_stars'
const juli = 'juli_moreira_lee', debbie = 'debbie_downtown_moreira'
const touch = 'touchstone', swift = 'swift', work = 'telework_contract', jail = 'jailbreak'
const expenditure = ['tree_line', 'tocsin', 'descent']
const deals = {
  events: { id: mirror, index: 84 },
  resource: { id: mirror, index: 17 },
  operation: { id: nebula, index: 41 },
  expense: { id: nuvem, index: 521 },
}
type Name = keyof typeof deals
const copies = (cards: string[]) => Object.fromEntries(cards.map(id => [id, 3]))
function pair(name: Name): [Deck, Deck] {
  const corp: Deck = {
    name: 'Action listeners', side: 'corp', format: 'open', identity: deals[name].id,
    cards: { send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      ...copies([hedge, 'palisade', 'tithe', 'whitespace', 'regolith_mining_license', 'mahkota_langit_grid',
        'b_1001', 'napd_cordon', ...(name === 'expense' ? [worker, 'tree_line', 'tocsin'] : ['lamplighter', 'csr_campaign', 'flyswatter'])]),
      petty_cash: name === 'expense' ? 3 : 2,
      ...(name === 'expense' && { slash_and_burn_agriculture: 1, descent: 3 }) },
  }
  const runner: Deck = {
    name: 'Played event', side: 'runner', format: 'open', identity: 'zahya_sadeghi_versatile_smuggler',
    cards: copies([juli, debbie, touch, swift, jail, work, 'afterimage', 'always_have_a_backup_plan', 'backstitching',
      'baker', 'blueberry_diesel', 'borrowed_goods', 'bravado', 'bukhgalter', 'carmen']),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid action registrations for ' + name)
  return [corp, runner]
}

type Plan = { name: Name; reverse?: boolean }
export const plans: Plan[] = [
  { name: 'events' }, { name: 'events', reverse: true },
  { name: 'resource' }, { name: 'operation' },
  { name: 'expense' }, { name: 'expense', reverse: true },
]

export function probe({ name, reverse }: Plan) {
  const { index } = deals[name]
  const lists = pair(name), picks: number[] = []
  const spec = { seed, index, mode: 'policy' as const }
  // On the third expend, Wage Workers can refund a click before or after
  // Nuvem's trash decision. Debbie, Swift and Touchstone all see Jailbreak
  // before the Runner picks its server.
  const corp = name === 'expense' ? [hedge, worker, 'draw', 'expend', 'expend', 'expend']
    : name === 'operation' ? [hedge, 'credit', 'credit', hedge]
    : name === 'resource' ? [hedge, 'draw', 'credit'] : ['credit', 'credit', 'credit']
  const runner = name === 'events' ? [debbie, swift, touch, jail]
    : name === 'resource' ? [juli, work, 'ability'] : ['credit', 'credit', 'credit', 'credit']
  const game = trace(lists, { ...spec, limit: 100 }, ({ phase, side, actions }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose
    let i = 0
    if (phase === 'action' && actions[0].kind !== 'end-turn') {
      const next = (side === 'corp' ? corp : runner).shift()
      if (!next) throw Error('Unexpected action in ' + name)
      i = ['credit', 'draw', 'expend', 'ability'].includes(next) ? find(next)
        : actions.findIndex(a => a.kind === 'play' && a.id === next)
    } else if (phase === 'mulligan') i = find('keep')
    else if (actions.length === 1) i = 0
    else if (phase !== 'choice') {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id === worker)
      i = rez >= 0 ? rez : find('continue')
    } else if (purpose === 'order') i = reverse ? actions.length - 1 : 0
    else if (purpose === 'run') i = actions.findIndex(a => a.mode === 'hq')
    else if (purpose === 'discard') i = actions.findIndex(a => a.id !== hedge && !expenditure.includes(a.id ?? ''))
    else if (actions[0].answer !== undefined) i = actions.findIndex(a => a.answer === (corp.length === 0))
    else if (actions.some(a => a.mode === 'gain')) i = actions.findIndex(a => a.mode === 'gain')
    else i = actions.findIndex(a => a.mode === 'decline')
    if (i < 0) throw Error('Missing ' + name + ' selection at step ' + picks.length)
    picks.push(i)
    return i
  })
  for (const r of game) {
    if (r.type !== 'step' || corp.length || runner.length ||
        r.phase !== (name === 'events' ? 'initiation' : 'response')) continue
    let j = 0
    return Array.from(trace(lists, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[j++]))
  }
  throw Error('Incomplete action probe for ' + name)
}
export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

