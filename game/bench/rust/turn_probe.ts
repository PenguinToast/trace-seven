/**
 * Manual turn and action timing from shuffled Open registrations. Each
 * run stops when priority returns after resolving all tested children.
 *
 * node --experimental-strip-types bench/rust/turn_probe.ts [--case N] [--verify EXE]
 * Cases are zero-based. Default stdout is private referee JSONL.
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { probe as score } from './score_probe.ts'
import { probe as steal } from './steal_listener_probe.ts'

const mav = 'mavirus'
const alarm = 'alarm_clock', leech = 'leech', fermenter = 'fermenter', phys = 'physarum_entangler'
const heli = 'heliamphora', under = 'underdome_irregulars', steel = 'steelskin_scarring'
const fly = 'flyswatter', pal = 'palisade', hedge = 'hedge_fund', csr = 'csr_campaign'
const clear = 'clearinghouse', adrian = 'adrian_seis', phat = 'phat_gioan_baotixita'
const nihilo = 'nihilo_agent', mercia = 'mercia_b4ll4rd'
const sable = 'nyusha_sable_sintashta_symphonic_prodigy', zahya = 'zahya_sadeghi_versatile_smuggler'
const pd = 'haas_bioroid_precision_design', clones = 'au_co_the_gold_standard_in_clones'
const melies = 'melies_u_only_the_brightest', reality = 'nbn_reality_plus', nebula = 'nebula_talent_management_making_stars'
const seed = 'e85turn'
const fixtures = {
  mavirus: { index: 3296, id: pd, first: [pal, mav], runner: [alarm, phys, heli, fermenter] },
  nested: { index: 240, id: pd, first: [fly], runner: [alarm, fermenter, leech, 'stowaway'] },
  alarm: { index: 40, id: pd, first: [fly], runner: [alarm, fermenter, leech] },
  inside: { index: 240, id: pd, first: [fly], runner: [alarm, phys, heli, fermenter] },
  action: { index: 76, id: melies, first: [pal], runner: [under, under, 'hq'] },
  purge: { index: 240, id: pd, first: [fly], runner: [phys, heli, fermenter] },
  start: { index: 41, id: clones, first: [clear, 'advance', csr], runner: [] },
  end: { index: 3, id: melies, first: [adrian, phat], runner: [] },
  tag: { index: 3, id: reality, first: [nihilo, phat], runner: [] },
  mercia: { index: 74, id: nebula, first: [hedge, mercia], runner: [] },
}
type Name = keyof typeof fixtures
function pair(name: Name): [Deck, Deck] {
  const deal = fixtures[name], special = deal.first.filter(id => ![pal, fly, hedge, 'advance', csr].includes(id))
  const corp: Deck = {
    name: 'Timing', format: 'open', side: 'corp', identity: deal.id,
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      ...Object.fromEntries([...special, fly, hedge, csr, pal, 'lamplighter', 'tithe', 'whitespace',
        'regolith_mining_license', 'mahkota_langit_grid', 'b_1001', 'napd_cordon']
        .slice(0, 11).map(id => [id, 3])), petty_cash: 2,
    },
  }
  const played = deal.runner.filter(id => id !== 'hq')
  const base = ['afterimage', 'always_have_a_backup_plan', 'backstitching', 'baker', 'blueberry_diesel',
    'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem', 'cats_cradle', 'cezve',
    'clean_getaway', 'concerto', 'cupellation']
  // Clearinghouse hits Steelskin Scarring with this registration and seed.
  if (name === 'start') base.splice(11, 3, 'tailgate', 'transfer_of_wealth', 'tread_lightly')
  const runner: Deck = {
    name: 'Hardware', format: 'open', side: 'runner', identity: played.includes(alarm) ? sable : zahya,
    cards: Object.fromEntries([...new Set([...(name === 'start' ? [steel] : played), ...base])]
      .slice(0, 15).map(id => [id, 3])),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid turn registrations for ' + name)
  return [corp, runner]
}

type Plan = {
  name: Name
  order: number[]
  variant?: 'skip' | 'fight' | 'remove' | 'noRez' | 'move' | 'draw' | 'decline' | 'bypass'
}

// Entries are successive order menu indices, including child windows.
// Verify the number of decisions on every branch before emitting a prefix.
export function* plans(): Generator<Plan> {
  for (const name of ['alarm', 'inside'] as const) {
    const n = name === 'inside' ? 3 : 2
    for (const order of [[0, 0, 0], [1, 0, 0], [1, 1, 1], [2, 1, 0], [0, 1, 1]])
      yield { name, order: order.slice(0, n) }
    yield { name, order: [1, 1, 0].slice(0, n), variant: 'fight' }
    yield { name, order: [1, 0], variant: 'skip' }
  }
  for (const i of [0, 1]) {
    for (const variant of [undefined, 'remove', 'noRez'] as const) yield { name: 'action', order: [i], variant }
    for (const variant of [undefined, 'draw'] as const) yield { name: 'tag', order: [i], variant }
    for (const variant of [undefined, 'move'] as const) yield { name: 'mercia', order: [i], variant }
    for (const j of [0, 1, 2]) {
      yield { name: 'start', order: [j, i] }
      yield { name: 'end', order: [j, i], variant: i === 0 ? 'move' : undefined }
    }
    yield { name: 'purge', order: [i] }
  }
  for (const i of [0, 1]) yield { name: 'nested', order: [1, i, i] }
  for (const i of [0, 1]) {
    yield { name: 'mavirus', order: [1, i, i] }
    yield { name: 'mavirus', order: [1, i], variant: 'decline' }
    yield { name: 'mavirus', order: [1, i, i, 0], variant: 'bypass' }
  }
}

export function probe({ name, order, variant }: Plan) {
  const deal = fixtures[name], decks = pair(name)
  const spec = { seed, index: deal.index, mode: 'policy' as const, limit: 100 }
  let c = 0, r = 0, k = 0
  const picks: number[] = []
  const game = trace(decks, spec, ({ actions, phase, side, focus, turn }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose, source = focus?.id
    const answer = (yes: boolean) => actions.findIndex(a => a.answer === yes)
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      const play = turn === 1 ? (side === 'corp' ? deal.first[c++] : deal.runner[r++])
        : name === 'purge' ? 'purge' : undefined
      if (!play || play === 'credit') i = find('credit')
      else if (play === 'purge' || play === 'advance') i = find(play)
      else if (play === 'hq') i = actions.findIndex(a => a.kind === 'run' && a.server === 'hq')
      else {
        const server = [pal, fly, mav].includes(play) ? 'hq' : [adrian, mercia].includes(play) ? 'rd'
          : [clear, csr, phat, nihilo].includes(play) ? 'new' : undefined
        i = actions.findIndex(a => a.kind === 'play' && a.id === play && (!server || a.server === server))
      }
    } else if (phase === 'choice') {
      if (purpose === 'order') i = order[k++]
      else if (purpose === 'access') i = actions.findIndex(a => a.id === mav)
      else if (purpose === 'purge') i = answer(variant !== 'decline')
      else if (source === alarm) i = answer(variant !== (purpose === 'run' ? 'skip' : 'fight'))
      else if (source === adrian && variant === 'move') i = actions.findIndex(a => a.mode === 'remote1')
      else if (source === mercia && variant === 'move') i = actions.findIndex(a => a.id === pal)
      else if (source === pal && purpose === 'install') i = actions.findIndex(a => a.server === 'hq')
      else if (source === reality) i = actions.findIndex(a => a.mode === (variant === 'draw' ? 'draw' : 'gain'))
      else if (source === melies) i = actions.findIndex(a => a.mode === 'hq')
      else if (source === under) i = variant === 'remove' ? 1 : 0
      else if (source === clear || source === csr || source === steel) i = answer(true)
      else if (purpose === 'discard') i = 0
      else i = actions.findIndex(a => a.answer === false || a.mode === 'decline')
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id &&
        !(name === 'mavirus' && a.id === pal && variant !== 'bypass') && deal.first.includes(a.id))
      i = rez >= 0 && variant !== 'noRez' ? rez : find('continue')
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (row.type !== 'step' || !k) continue
    const stop = name === 'purge' ? row.phase === 'response' :
      row.phase === 'action' && row.side === (name === 'action' || name === 'start' ? 'corp' : 'runner')
    if (!stop) continue
    if (k !== order.length) throw Error('Unexpected number of orders for ' + name)
    let i = 0
    return Array.from(trace(decks, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Did not reach the next decision for ' + name)
}

// Reuse opening hands and legal choices. Cyberdex purges during its score,
// Witch Hunt waits for actionEnd, and Daeg can charge Cacophony to exactly
// two by the end of the Runner's last click. Follow its nested sabotage.
const extra = [{ id: 'cyberdex_sandbox' }, { id: 'witch_hunt' }, { id: 'cacophony' }]
function follow(id: string) {
  const sabotage = id === 'cacophony'
  const rows = sabotage ? steal({ name: 'first', reverse: true }) : score(id).rows
  const game = rows[0]
  if (game.type !== 'game' || !game.seed.endsWith('/' + game.index)) throw Error('Missing opening for ' + id)
  const picks = rows.filter(r => r.type === 'step').map(r => r.choice)
  const seed = game.seed.slice(0, game.seed.lastIndexOf('/'))
  const spec = { seed, index: game.index, mode: 'policy' as const }
  const pair: [Deck, Deck] = [game.corp, game.runner]
  let i = 0
  if (sabotage) {
    const prefix = picks.length
    for (const row of trace(pair, { ...spec, limit: prefix + 12 }, ({ actions, focus }) => {
      if (i < prefix) return picks[i++]
      const pick = actions.length === 1 ? 0 : focus?.id === id
        ? actions.findIndex(a => a.answer === true) : actions.findIndex(a => a.pickPurpose === 'trash')
      picks.push(pick)
      return pick
    })) {
      if (row.type === 'step' && row.step >= prefix && row.phase === 'end-window') break
    }
    i = 0
  }
  return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
}

export const check = reactionCases([...plans(), ...extra], p => 'id' in p ? follow(p.id) : probe(p))
if (import.meta.main) runCases(check)
