/** Only a seat's projected observations and its own hand enter the models.
 * Column order is shared by data collection, fitting and inference. */
import { cards } from '../../catalog.ts'
import type { Face, Server, View } from '../../types.ts'
import { lethalCore } from '../runner/core.ts'
import { classes, supports } from '../encounters.ts'
import { features as remoteFeatures } from '../remoteBelief.ts'

const cap = (x: number, n: number) => Math.min(n, Math.max(0, x)) / n
const amt = (f: Face) => f.counters?.advancement ?? 0
const type = (f: Face) => cards[f.id ?? '']?.type
const plans = ['rush', 'assets', 'damage', 'blackout', 'paywall', 'fortress', 'demolition', 'overwrite', 'skunkworks']
const has = (fs: Face[], id: string) => Number(fs.some(f => f.id === id))

export function features(v: View): number[] {
  if (v.runner.deckOrder || v.corp.deckOrder) throw Error('A value estimate requires a seat projection')
  const r = v.runner, c = v.corp, hand = v[v.side].hand
  const ice = v.servers.flatMap(s => s.ice), roots = v.servers.flatMap(s => s.root)
  const sites = v.servers.filter(s => s.id.startsWith('remote'))
  const breakers = v.rig.filter(f => classes[f.id ?? ''])
  const ready = (f: Face) => !!f.id && breakers.some(b => supports(b.id!, f))
  const agendas = roots.filter(f => type(f) === 'agenda')
  const guard = (s: Server) => [
    cap(s.ice.length, 4), cap(s.ice.filter(f => f.rezzed).length, 3),
    cap(s.ice.filter(f => f.id && !ready(f)).length, 3),
  ]
  const card = (id: string) => has(v.rig, id)
  const h = v.heist, systems = h?.systems
  const economy = ['sure_gamble', 'creative_commission', 'clean_getaway', 'hedge_fund', 'government_subsidy', 'hansei_review']
  const self = v.side === 'runner'
  const corpFaction = cards[c.identity.id ?? '']?.faction, runnerFaction = cards[r.identity.id ?? '']?.faction
  return [
    cap(v.turn, 16), Number(v.active === 'runner'), Number(!!h),
    cap(r.points, 7), cap(c.points, 7), cap(r.goal - r.points, 7), cap(c.goal - c.points, 7),
    Number(r.points >= r.goal - 2), Number(c.points >= c.goal - 2),
    cap(r.credits, 6), cap(r.credits, 18), cap(c.credits, 6), cap(c.credits, 18),
    cap(r.hand.length, 6), cap(c.hand.length, 6), cap(r.handSize, 6),
    cap(r.deck, 35), cap(c.deck, 40), cap(r.tags ?? 0, 3), cap(c.badPub ?? 0, 3),
    cap(v.rig.length, 9), cap((r.maxMemory ?? 4) - (r.memory ?? 0), 5),
    ...['barrier', 'code gate', 'sentry', 'ai'].map(cls => +breakers.some(f => classes[f.id!] === cls)),
    ...['coalescence', 'k2cp_turbine', 'boomerang', 'conduit', 'docklands_pass', 'wake_implant_v2a_jrj',
      'daily_casts', 'gourmand', 'devadatta_drone', 'dreamnet', 'cacophony', 'swift'].map(card),
    cap(v.rig.reduce((n, f) => n + (f.counters?.power ?? 0) + (f.counters?.virus ?? 0), 0), 9),
    cap(r.scored.filter(f => f.id === 'jeitinho').length, 2),
    ...guard(v.servers.find(s => s.id === 'hq')!), ...guard(v.servers.find(s => s.id === 'rd')!),
    cap(sites.length, 6), cap(ice.length, 10), cap(ice.filter(f => f.rezzed).length, 7),
    cap(sites.filter(s => s.ice.length && s.root.length).length, 4),
    cap(roots.filter(f => f.rezzed && type(f) === 'asset').length, 5),
    cap(roots.filter(f => !f.rezzed).length, 5), cap(Math.max(0, ...roots.map(amt)), 4),
    cap(agendas.length, 3), cap(Math.max(0, ...agendas.map(amt)), 4),
    cap(hand.filter(f => economy.includes(f.id ?? '')).length, 3),
    cap(hand.filter(f => type(f) === (self ? 'program' : 'ice')).length, 4),
    cap(hand.filter(f => type(f) === 'agenda').length, 4),
    cap(hand.filter(f => type(f) === (self ? 'event' : 'operation')).length, 5),
    cap(systems?.corp.length ?? 0, 3), cap(systems?.runner.length ?? 0, 3),
    ...['anarch', 'criminal', 'shaper'].map(k => +(runnerFaction === k)),
    ...['jinteki', 'nbn', 'weyland_consortium', 'haas_bioroid'].map(k => +(corpFaction === k)),
    ...plans.map(k => +(h?.plan === k)),
  ]
}

// Snapshot once per Runner action turn. Handles track continuity only. An
// install that replaced a slot inherits neither its age nor its advancement.
export type History = {
  turn: number
  known: Record<string, { since: number; adv: number }>
  hand: number
  credits: number
  deck: number
  score: number
  ice: number
}
export function snapshot(v: View, prev?: History): History {
  const known: History['known'] = {}
  for (const s of v.servers) for (const f of s.root) known[f.uid] = {
    since: prev?.known[f.uid]?.since ?? v.turn, adv: amt(f),
  }
  return { turn: v.turn, known, hand: v.corp.hand.length, credits: v.corp.credits, deck: v.corp.deck,
    score: v.corp.points, ice: v.servers.reduce((n, s) => n + s.ice.length, 0) }
}

export function behavior(v: View, prev?: History) {
  if (v.side !== 'runner' || v.corp.deckOrder || v.runner.deckOrder) throw Error('Expected Runner view')
  const c = v.corp, diff = (n: number, scale: number) => Math.max(-1, Math.min(1, n / scale))
  const totalIce = v.servers.reduce((n, s) => n + s.ice.length, 0)
  return [
    cap(c.hand.length, 6), cap(c.deck, 44), cap(c.points, 7), cap(v.runner.points, 7), cap(c.credits, 12),
    cap(v.turn, 14), Number(!prev),
    diff(c.hand.length - (prev?.hand ?? c.hand.length), 4), diff(c.credits - (prev?.credits ?? c.credits), 10),
    diff((prev?.deck ?? c.deck) - c.deck, 5), diff(c.points - (prev?.score ?? c.points), 3),
    diff(totalIce - (prev?.ice ?? totalIce), 3),
    cap(v.servers.flatMap(s => s.root).filter(f => !f.id && !prev?.known[f.uid]).length, 3),
    ...plans.map(k => +(v.heist?.plan === k)),
  ]
}
export function location(v: View, s: Server, prev?: History) {
  const seen = Object.fromEntries(Object.entries(prev?.known ?? {}).map(([k, f]) => [k, f.since]))
  const fresh = s.root.filter(f => !f.id && !prev?.known[f.uid])
  return [
    ...remoteFeatures(v, s, seen), ...behavior(v, prev), cap(fresh.length, 2),
    cap(Math.max(0, ...s.root.filter(f => !f.id).map(f => amt(f) - (prev?.known[f.uid]?.adv ?? 0))), 3),
    Number(s.id === 'remote1'), Number(s.ice.length > 0 && fresh.length > 0),
  ]
}

// Richer leaf estimate for the Runner. Price the next grip against liquid
// credits and available cards after the play, including mandatory core damage.
export function readiness(v: View) {
  if (v.side !== 'runner' || v.corp.deckOrder || v.runner.deckOrder) throw Error('Expected Runner view')
  const r = v.runner, hand = r.hand
  const core = ['marrow', 'basilar_synthgland_2kvj', 'running_hot']
  const setup = [...core, 'sure_gamble', 'clean_getaway',
    'creative_commission', 'vrcation', 'devadatta_drone', 'wake_implant_v2a_jrj', 'docklands_pass',
    'conduit', 'swift', 'boomerang', 'mayfly', 'overclock', 'jeitinho']
  const installed = (id: string) => has(v.rig, id)
  const open = (id: string) => r.credits >= (cards[id]?.cost ?? 0) && (!core.includes(id) || !lethalCore(r, id, true))
  return [
    ...setup.map(id => has(hand, id)),
    ...setup.map(id => +!!(has(hand, id) && open(id))),
    ...['marrow', 'basilar_synthgland_2kvj', 'jeitinho', 'dreamnet', 'devadatta_drone'].map(installed),
    cap(hand.filter(f => !!classes[f.id ?? '']).length, 3),
    cap(hand.filter(f => f.id && open(f.id)).length, 5),
    cap(Math.max(0, 5 - r.credits), 5) * has(hand, 'sure_gamble'),
    cap(Math.max(0, 2 - r.credits), 2) * has(hand, 'running_hot'),
  ]
}
