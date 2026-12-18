/**
 * Legal opening lines for first-trash rewards, self-trash as a cost, and
 * Saisentan's conditional listener on a subroutine granted by Stick and Poke.
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/trash_probe107.ts --listeners [--verify EXE]
 */
import assert from 'node:assert/strict'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'
import { plans as accessPlans, probe as accessTrash } from './trash_probe.ts'

const trend = 'aggressive_trendsetting', campaign = 'csr_campaign'
const sentry = 'saisentan', asset = 'storgotic_resonator', hedge = 'hedge_fund'
const demo = 'demolisher', noise = 'cacophony', flip = 'flip_switch'
const hiram = 'hiram_0mission_svensson_shadow_of_the_past'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const corp = (hb: boolean): Deck => ({
  name: 'Trash reactions', identity: hb ? 'thule_subsea_safety_below' : 'jinteki_restoring_humanity',
  side: 'corp', format: 'open',
  cards: triples('send_a_message', 'offworld_office', 'superconducting_hub', hb ? trend : 'false_lead',
    hb ? campaign : sentry, hb ? 'hostile_architecture' : asset, hedge, 'b_1001', 'regolith_mining_license',
    'whitespace', 'tithe', 'palisade', 'petty_cash', 'lamplighter', 'flyswatter'),
})
const anarch: Deck = {
  name: 'Programs', identity: 'rene_loup_arcemont_party_animal', side: 'runner', format: 'open',
  cards: triples('abaasy', 'audrey_v2', 'banner', 'begemot', 'boi_tata', 'botulus', 'buzzsaw', 'chisel',
    'cleaver', 'corsair', 'fermenter', 'gourmand', 'hantu', 'heliamphora', 'hush'),
}
const consoles: Deck = { ...anarch, cards: { ...anarch.cards, [demo]: 3, [noise]: 3 } }
const shaper: Deck = {
  name: 'Jack out', identity: hiram, side: 'runner', format: 'open',
  cards: triples(flip, 'aircheck', 'aniccam', 'azimat', 'beta_build', 'burner', 'cataloguer', 'chromatophores',
    'coalescence', 'conduit', 'cordyceps', 'creative_commission', 'echelon', 'euler', 'simulchip'),
}

const stick = 'stick_and_poke'
const granted: Deck = { ...anarch, cards: { ...anarch.cards, [stick]: 3 } }

type Plan = { deal: 92; deny?: boolean; reverse?: boolean; lastClick?: boolean }
  | { deal: 12 | 0 }
  | { deal: 31; reverse?: boolean; miss?: boolean }
  | { access: Parameters<typeof accessTrash>[0] }
const plans: Plan[] = [
  { deal: 92, deny: true }, { deal: 12 }, { deal: 31 }, { deal: 0 },
  { deal: 92, reverse: true }, { deal: 92, lastClick: true },
  { deal: 31, reverse: true }, { deal: 31, miss: true },
  ...Array.from(accessPlans(), access => ({ access })),
]

function probe(plan: Plan) {
  if ('access' in plan) return accessTrash(plan.access)
  const { deal } = plan
  const runner = deal === 92 ? consoles : deal === 12 ? anarch : deal === 31 ? granted : shaper
  const company = corp(deal === 92)
  assert.ok(canPair(company, runner) && !validate(company).length && !validate(runner).length)

  const score = [trend, 'advance', 'advance', 'advance', campaign]
  const buy = ['credit', 'credit', demo, noise, 'credit']
  if (plan.deal === 92 && plan.lastClick) buy.push('credit', 'credit')
  const c = deal === 92 ? score : deal === 0 ? [sentry] : [hedge, asset, sentry]
  const r = deal === 92 ? [...buy, 'remote2'] : deal === 0 ? [flip, 'hq'] : deal === 12 ? ['draw', 'draw', 'hq']
    : [stick, 'draw', 'credit', 'credit', 'draw', 'draw', 'draw', 'hq']
  const reverse = 'reverse' in plan && plan.reverse
  const miss = plan.deal === 31 && plan.miss
  const orders: string[][] = []
  let offered = 0, clicks = 0
  const rows = Array.from(trace([company, runner], {
    seed: 'trash107', index: deal, mode: 'policy', limit: deal === 92 ? 91 : deal === 0 ? 30 : deal === 12 ? 48 : 88,
    tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true,
  }, ({ phase, turn, side, actions, focus, corp }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (find('score') >= 0) return find('score')
    if (phase === 'action') {
      if (turn === 3 && side === 'corp' && !clicks) clicks = corp.clicks
      const next = (side === 'corp' ? c : r).shift() ?? 'credit'
      if (['credit', 'draw', 'advance'].includes(next)) return find(next)
      if (['remote2', 'hq'].includes(next)) return actions.findIndex(a => a.kind === 'run' && a.server === next)
      return actions.findIndex(a => a.kind === 'play' && a.id === next && (!a.server || a.server === (next === sentry ? 'hq' : 'new')))
    }
    if (phase === 'access') return actions.findIndex(a => a.access === (deal === 92 ? 'trash' : 'leave'))
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'order') {
        assert.ok(actions.every(a => a.trigger === 'trash'))
        orders.push(actions.map(a => a.id!))
        return reverse ? 1 : 0
      }
      if (focus?.id === trend && plan.deal === 92) {
        offered++
        return actions.findIndex(a => a.answer === !!plan.deny)
      }
      if (focus?.id === sentry) return miss ? 0 : 1 // Event or Program
      return 0
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === sentry || a.id === asset))
    if (rez >= 0) return rez
    const use = actions.findIndex(a => a.id === flip && a.abilityMode === 'jack-out')
    return use >= 0 ? use : find('continue')
  }))

  const end = rows.at(-1)
  assert.ok(end?.type === 'end' && end.truncated)
  assert.equal(c.length + r.length, 0)
  let expected: string[]
  if (plan.deal === 92) {
    // The active Runner resolves both rewards before the scored Corp agenda.
    assert.deepEqual(orders, [[demo, noise]])
    assert.equal(offered, plan.lastClick ? 0 : 1)
    assert.equal(clicks, plan.deny ? 3 : 4)
    expected = reverse ? [noise, demo, trend] : [demo, noise, trend]
  } else if (plan.deal === 0) {
    assert.deepEqual(end.state.runner.discard, [flip])
    assert.ok(!end.state.run)
    expected = [hiram]
  } else {
    // Program-only grip. Each printed row supplies its own nonrecursive bonus.
    // Only damage from the added arrow can match Saisentan's trash listener.
    const extra = plan.deal === 31 && !miss
    assert.deepEqual(orders, extra ? [[sentry, asset]] : [])
    assert.equal(end.state.runner.discard.length, extra ? 8 : miss ? 4 : 6)
    expected = extra ? (reverse ? [asset, sentry] : [sentry, asset]) : [asset]
  }
  if (rows[0].type === 'game' && rows[0].listeners) {
    const fired = rows.flatMap(row => row.type === 'game' ? [] : row.listeners ?? [])
      .filter(key => key.startsWith('fire:trash:')).map(key => key.split(':')[2])
    assert.deepEqual(fired, expected)
  }
  return rows
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
