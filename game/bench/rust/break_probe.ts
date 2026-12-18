/**
 * Legal Open runs through paid breaks, click breaks and resolved arrows.
 *
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/break_probe.ts --listeners [--verify EXE]
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { probe as flux } from './flux_probe.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const corp: Deck = {
  name: 'Arrows', side: 'corp', format: 'open', identity: 'haas_bioroid_precision_design',
  cards: { ...triples('send_a_message', 'offworld_office', 'orbital_superiority', 'hedge_fund', 'palisade',
    'tithe', 'whitespace', 'csr_campaign', 'petty_cash', 'regolith_mining_license', 'bran_1_0', 'tyr', 'b_1001'),
    gold_farmer: 1, lethe: 1, mycoweb: 1, nanisivik_grid: 1, zato_city_grid: 1, flyswatter: 1 },
}
const rain = 'raindrops_cut_stone', cash = 'sure_gamble', hedge = 'hedge_fund', tailor = 'the_tungsten_tailor'
const wait = ['credit', 'credit', 'credit', 'credit']
const save = [cash, ...wait, 'credit']
const plans = [
  // The two break effects and one fullBreak are ordered before Gold Farmer.
  { deal: 1338, limit: 82, corp: ['gold_farmer'], runner: [cash, 'flux_capacitor', tailor, 'makler', 'credit', 'hq'], source: 'makler' },
  { deal: 18, limit: 43, corp: ['whitespace'], runner: [cash, 'abaasy', 'hq'], source: 'abaasy' },
  { deal: 18, limit: 80, corp: ['whitespace'], runner: [...save, 'lobisomem', 'hq'], source: 'lobisomem' },
  { deal: 215, limit: 80, corp: [hedge, 'lethe'], runner: [...save, 'bukhgalter', 'hq'], source: 'bukhgalter' },
  { deal: 17, limit: 80, corp: ['tithe'], runner: [...save, 'orca', 'hq'], source: 'orca' },
  // Tyr remains active for the three clicks spent on Brân in a different server.
  { deal: 19, limit: 128, corp: [hedge, 'tyr', 'credit', 'bran_1_0'], runner: ['hq', ...wait, 'archives'], source: 'click' },
  // Normal end-the-run, a copied Tithe arrow, a facedown Archives card, and
  // an arrow resolving after the source ice has been trashed for the cost.
  { deal: 11, limit: 33, corp: ['whitespace'], runner: [rain], source: rain },
  { deal: 17, limit: 39, corp: [hedge, 'mycoweb', 'tithe'], runner: [rain], source: rain },
  { deal: 0, limit: 36, corp: ['nanisivik_grid', 'draw', 'draw'], runner: [rain], source: rain },
  { deal: 12, limit: 34, corp: ['zato_city_grid', 'palisade'], runner: [rain], source: rain },
  { charge: false }, { charge: true },
] as const

function probe(plan: typeof plans[number]) {
  if ('charge' in plan) return flux('curupira', plan.charge)
  const { deal: index, source, limit } = plan
  const runner: Deck = {
    name: 'Breaker', side: 'runner', format: 'open', identity: 'tao_salonga_telepresence_magician',
    cards: triples('flux_capacitor', 'aircheck', 'aniccam', 'azimat', 'basilar_synthgland_2kvj',
      'beatriz_friere_gonzalez', 'beta_build', 'burner', 'cataloguer', 'chromatophores', 'coalescence',
      'conduit', cash, source === 'click' ? rain : source, source === 'makler' ? tailor : 'euler'),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid break registrations')
  const c: string[] = [...plan.corp], r: string[] = [...plan.runner]
  const installed = new Set(c)
  const remote = installed.has('zato_city_grid')
  return Array.from(trace([corp, runner], {
    seed: 'arrows', index, mode: 'policy', limit, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true,
  }, ({ side, actions, phase, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const by = (id: string) => actions.findIndex(a => a.id === id)
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const next = (side === 'corp' ? c : r).shift() ?? 'credit'
      if (next === 'credit' || next === 'draw') return find(next)
      if (next === 'hq' || next === 'archives') return actions.findIndex(a => a.kind === 'run' && a.server === next)
      const elsewhere = next === 'bran_1_0' || next === 'tithe' && installed.has('mycoweb')
      const server = remote ? (next === 'palisade' ? 'remote1' : 'new') : elsewhere ? 'archives' : 'hq'
      return actions.findIndex(a => a.kind === 'play' && a.id === next && (!a.server || a.server === server))
    }
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'run') return actions.findIndex(a => a.mode === (remote ? 'remote1' : 'hq'))
      if (actions[0].pickPurpose === 'discard') return by('palisade')
      if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
      if (focus?.id === 'mycoweb') return by('tithe')
      return 0 // Resolve the first listener, accept, or select the first arrow.
    }
    if (phase === 'movement' && !installed.has('nanisivik_grid') && find('jack-out') >= 0) return find('jack-out')
    if (phase === 'encounter-ice' && side === 'runner' && source !== rain) {
      const i = actions.findIndex(a => source === 'click' ? a.kind === 'runner-ability' : a.dynamic === 'auto-pump-and-break')
      if (i >= 0) return i
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && a.id && installed.has(a.id))
    return rez >= 0 ? rez : find('continue')
  }))
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
