/**
 * Open registrations. Reuse one shuffle to install under Tranquility while
 * the Runner has Shelter. The active player's listener fires first.
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/install_return_probe.ts --listeners --verify EXE
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const grid = 'tranquility_home_grid', shelter = 'lago_paranoa_shelter'
const hub = 'superconducting_hub', vapor = 'vaporframe_fabricator'
const plans = [
  { origin: 'warm', limit: 48 },
  { origin: 'click', limit: 50 },
  { origin: 'trash', limit: 48 },
  { origin: 'steal', limit: 52 },
] as const

export function probe({ origin, limit }: typeof plans[number]) {
  const steal = origin === 'steal', breach = origin === 'trash' || steal
  const asset = steal ? 'spin_doctor' : origin === 'warm' ? 'warm_reception' : vapor
  const corp: Deck = {
    name: 'Grid', format: 'open', side: 'corp',
    identity: steal ? 'poetri_luxury_brands_all_the_rage' : 'haas_bioroid_precision_design',
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      palisade: 3, regolith_mining_license: 3, [asset]: 3, whitespace: 3, tranquility_home_grid: 3, perfect_recall: 2,
    },
  }
  const runner: Deck = {
    name: 'Shelter', format: 'open', side: 'runner', identity: 'tao_salonga_telepresence_magician',
    cards: {
      aircheck: 3, azimat: 3, beta_build: 3, propeller: 3, lago_paranoa_shelter: 3, nanuq: 3,
      coalescence: 3, conduit: 3, cordyceps: 3, creative_commission: 3,
      word_on_the_street: 3, sure_gamble: 3, mantle: 3, simulchip: 3, mayfly: 3,
    },
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid install return registrations')
  const plays = [grid, steal ? hub : asset]
  const moves = [shelter, 'credit', 'credit', breach ? 'run' : 'credit']
  const sequence: string[] = []
  const spec = { seed: 'grid', index: 21, mode: 'policy' as const, limit, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true }
  const rows = Array.from(trace([corp, runner], spec, ({ turn, phase, side, actions, focus }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      if (origin === 'click' && turn === 2 && side === 'corp') return find('ability', vapor)
      const next = (side === 'corp' ? plays : moves).shift()
      if (!next || next === 'credit') return find('credit')
      if (next === 'run') return find('run', undefined, steal ? 'remote1' : 'remote2')
      return find('play', next, side === 'runner' ? undefined : next === hub ? 'remote1' : 'new')
    }
    if (phase === 'access') {
      if (focus?.id === asset && steal) sequence.push('access')
      return actions.findIndex(a => a.access === (steal ? (focus?.id === hub ? 'steal' : 'leave') : 'trash'))
    }
    if (phase === 'choice') {
      const purpose = actions[0].pickPurpose
      if (purpose === 'access') return actions.findIndex(a => a.id === grid)
      if (purpose === 'replace' || purpose === 'derez') return actions.findIndex(a => a.mode === 'decline')
      if (purpose === 'install') return actions.findIndex(a => a.id === (steal ? asset : hub) || a.server === 'remote1')
      if (focus?.id === grid) { sequence.push(grid); return 0 }
      if (focus?.id === shelter) sequence.push(shelter)
      else if (steal && !focus) sequence.push('include')
      else throw Error('Unexpected install choice')
      return actions.findIndex(a => a.answer === true)
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === grid || a.id === asset))
    return rez >= 0 ? rez : find('continue')
  }))
  const expected = steal ? ['include', shelter, grid, 'access'] : breach ? [shelter, grid] : [grid, shelter]
  const last = rows.at(-2)
  if (sequence.join() !== expected.join() || last?.type !== 'step' || last.phase !== 'response' || last.view.run)
    throw Error('Unexpected install sequence for ' + origin + ' ' + sequence.join())
  return rows
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
