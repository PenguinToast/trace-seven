/** Candidate generation and seat-only features for the Runner plan ranker.
 * The broad pool is cheap. Only the shortlist reaches engine search. */
import { cards } from '../../catalog.ts'
import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { price, classes } from '../encounters.ts'
import { esa, padma, delayCore, lethalCore } from '../runner/core.ts'
import { next, options, type Option, type Intent } from './plans.ts'

const setupCards = ['marrow', 'basilar_synthgland_2kvj', 'running_hot', 'sure_gamble', 'devadatta_drone',
  'wake_implant_v2a_jrj', 'docklands_pass', 'conduit', 'swift', 'daily_casts', 'jeitinho']
const notable = [...setupCards, 'clean_getaway', 'overclock', 'creative_commission', 'vrcation',
  'boomerang', 'mayfly', 'gourmand', 'coalescence', 'steelskin_scarring']
const name = (x: Context, a: Action) => a.id ?? x.face(a.card)?.id ?? ''
const scale = (n: number, cap: number) => Math.min(1, Math.max(0, n) / cap)
const oneHot = (keys: string[], k: string) => keys.map(id => +(id === k))

export function pool(x: Context, best: Action, scores: Map<string, number>, width: number) {
  const original = options(x, best, scores, width, true)
  if (x.v.side !== 'runner' || x.v.phase !== 'action') return { original, all: original }
  const all = original.slice()
  const v = x.v, r = v.runner
  function add(first?: Action, intent?: Intent) {
    if (!first || first.dynamic || first.secondary || first.playWarning || first.replaces?.length) return
    const id = name(x, first)
    if (first.kind === 'play' && (lethalCore(r, id, true) || delayCore(x, id))) return
    if (first.kind === 'play' && cards[id]?.type === 'program' &&
        (cards[id].memory ?? 0) + (r.memory ?? 0) > (r.maxMemory ?? 4)) return
    // Plain direct runs and immediately playing a setup goal are identical
    // to handing the rest of the turn to the regular policy.
    if (intent?.kind === 'raid' && first.kind === 'run') intent = undefined
    if (intent?.kind === 'setup' && first.kind === 'play' && id === intent.card) intent = undefined
    if (all.some(o => name(x, o.first) === id && o.first.kind === first.kind && o.first.server === first.server &&
        o.first.abilityMode === first.abilityMode && JSON.stringify(o.intent) === JSON.stringify(intent))) return
    all.push({ first, intent })
  }
  const offer = (i: Intent) => add(next(x, i), i)
  // Leave a credit after installing Marrow for a possible Running Hot.
  // A Sure Gamble sequence can start with a basic credit even when another
  // play is legal. Resolve all follow-up prompts with the regular pilot.
  for (const card of setupCards) {
    if (!r.hand.some(f => f.id === card) || (v.rig.some(f => f.id === card) && card !== 'daily_casts')) continue
    const reserve = card === 'sure_gamble' ? 0 : card === 'running_hot' ? 2 : 1
    offer({ kind: 'setup', card, reserve })
  }
  const lanes = v.servers.filter(s => !s.id.startsWith('remote') || s.root.length)
  for (const via of ['clean_getaway', 'overclock', 'jailbreak']) {
    if (!r.hand.some(f => f.id === via)) continue
    for (const s of lanes) {
      if (via === 'jailbreak' && !['rd', 'hq'].includes(s.id)) continue
      offer({ kind: 'raid', via, lane: s.id, reserve: 0 })
    }
  }
  for (const s of lanes) offer({ kind: 'raid', lane: s.id, reserve: 0 })
  const available = v.actions.filter(a => ['run', 'ability', 'play', 'credit', 'draw', 'remove-tag'].includes(a.kind) &&
    (scores.get(a.key) ?? -100) > -50).sort((a, b) => scores.get(b.key)! - scores.get(a.key)!)
  for (const a of available) add(a)
  return { original, all }
}

export function vector(x: Context, o: Option, scores: Map<string, number>) {
  const { v } = x, r = v.runner, c = v.corp
  if (v.side !== 'runner' || r.deckOrder || c.deckOrder) throw Error('Plan ranking requires a Runner projection')
  const a = o.first, intent = o.intent, id = name(x, a)
  const lane = intent?.kind === 'raid' ? intent.lane : a.server
  const s = lane && x.server(lane)
  const reserve = intent?.kind === 'setup' || intent?.kind === 'raid' ? intent.reserve : 0
  const setupTarget = intent?.kind === 'setup' ? intent.card : ''
  const cost = a.creditCost ?? (a.kind === 'play' ? cards[id]?.cost : 0) ?? 0
  const known = s ? s.ice.reduce((n, f) => n + (f.id ? Math.min(10, price(x, f, s)) : 0), 0) : 0
  const hidden = s ? s.ice.filter(f => !f.id).length : 0
  const creditsAfter = r.credits - cost - known
  const events = (ids: string[]) => ids.map(t => +r.hand.some(f => f.id === t))
  const installed = (ids: string[]) => ids.map(t => +v.rig.some(f => f.id === t))
  const score = Math.max(-1, Math.min(1, (scores.get(a.key) ?? 0) / 18))
  const hiddenRoot = s && s.id.startsWith('remote') && s.root.some(f => !f.id)
  return [
    +(r.identity.id === esa), +(r.identity.id === padma), +!!v.heist,
    scale(v.turn, 10), scale(r.credits, 10), scale(r.clicks, 5), scale(r.hand.length, 6), scale(r.handSize, 7),
    scale(r.points, 7), scale(c.points, 7), scale(c.credits, 12), scale(c.hand.length, 5), scale(r.tags ?? 0, 2),
    scale(r.deck, 30), scale(c.deck, 35), scale((r.maxMemory ?? 4) - (r.memory ?? 0), 4),
    +!!x.m.usedTools?.includes(r.identity.uid), +!!(v.heist?.plan === 'damage' || v.heist?.plan === 'demolition'),
    ...events(notable), ...installed(['marrow', 'basilar_synthgland_2kvj', 'wake_implant_v2a_jrj', 'devadatta_drone',
      'docklands_pass', 'conduit', 'swift', 'jeitinho']),
    ...oneHot(['run', 'ability', 'play', 'credit', 'draw', 'remove-tag'], a.kind),
    ...oneHot(notable, id), +!!classes[id], ...oneHot(['bank', 'setup', 'raid'], intent?.kind ?? ''),
    ...oneHot(setupCards, setupTarget),
    ...oneHot(['rd', 'hq', 'archives', 'remote'], lane?.startsWith('remote') ? 'remote' : lane ?? ''),
    score, scale(cost, 6), scale(reserve, 4), scale(known, 10), scale(hidden, 3),
    scale(creditsAfter, 10), +(creditsAfter < 1), +(creditsAfter < 5 && r.hand.some(f => f.id === 'sure_gamble')),
    +(creditsAfter < 2 && r.hand.some(f => f.id === 'running_hot')),
    s ? scale(s.ice.length, 4) : 0, s ? scale(s.root.length, 3) : 0,
    s ? scale(Math.max(0, ...s.root.map(f => f.counters?.advancement ?? 0)), 3) : 0,
    s ? +s.root.some(f => f.id && cards[f.id].type === 'agenda') : 0,
    s && hiddenRoot ? x.agendaProbability(s) : 0,
  ]
}

export type Ranker = { version: number; dim: number; hidden: number[][]; out: number[] }
export type Proposal = { mode: 'expanded' | 'ranked' | 'hybrid' | 'diverse'; model?: Ranker }
export function logit(net: Ranker, x: number[]) {
  if (net.version !== 1 || net.dim !== x.length || net.out.length !== net.hidden.length || !net.out.length)
    throw Error('Incompatible proposal model')
  let z = 0
  for (let k = 0; k < net.hidden.length; k++) {
    const h = net.hidden[k]
    if (h.length !== x.length + 1) throw Error('Incompatible proposal features')
    let activation = h[x.length]
    for (let j = 0; j < x.length; j++) activation += h[j] * x[j]
    z += net.out[k] * Math.max(0, activation)
  }
  if (!Number.isFinite(z)) throw Error('Nonfinite proposal estimate')
  return z
}

export function shortlist(x: Context, best: Action, scores: Map<string, number>, width: number, cfg: Proposal) {
  const { original, all } = pool(x, best, scores, width)
  if (!cfg.model && cfg.mode !== 'expanded') throw Error('A learned proposal requires ranker weights')
  const rating = new Map<Option, number>()
  for (const o of all) {
    if (cfg.mode === 'expanded') {
      // Compare the same menu with a fixed ordering. Prefer a funding
      // sequence or a profitable run event through an inexpensive lane.
      const raid = o.intent?.kind === 'raid' ? o.intent : undefined
      const target = raid && x.server(raid.lane)
      const bonus = o.intent?.kind === 'setup' ? 4 : raid?.via === 'clean_getaway' ?
        4 - (target?.ice.length ?? 0) * 1.5 : 0
      rating.set(o, (scores.get(o.first.key) ?? -10) + bonus)
    } else rating.set(o, logit(cfg.model!, vector(x, o, scores)))
  }
  const ranked = all.slice(1).sort((a, b) => rating.get(b)! - rating.get(a)!)
  const selected = [original[0]]
  function add(o?: Option) {
    if (o && selected.length < width && !selected.includes(o)) selected.push(o)
  }
  // Always leave a route to the highest-priority scoring remote. When
  // pressure is urgent, only storing up money can hand the Corp the game.
  const threat = original.find(o => {
    const lane = o.intent?.kind === 'raid' ? o.intent.lane : o.first.server
    const s = lane?.startsWith('remote') ? x.server(lane) : undefined
    return !!s?.root.some(f => (f.counters?.advancement ?? 0) > 0 || !!f.id && cards[f.id].type === 'agenda')
  })
  add(threat)
  if (cfg.mode === 'diverse') {
    // Several unrezzed remotes can look identical. Give each objective a
    // hearing before spending more simulations on alternate routes to it.
    const family = (o: Option) => {
      const i = o.intent, lane = i?.kind === 'raid' ? i.lane : o.first.server
      if (lane) return lane.startsWith('remote') ? 'remote' : lane
      if (i?.kind === 'bank' || ['credit', 'draw'].includes(o.first.kind)) return 'resources'
      if (i?.kind === 'setup') return 'setup'
      const id = name(x, o.first)
      if (['sure_gamble', 'clean_getaway', 'creative_commission'].includes(id)) return 'resources'
      return 'setup'
    }
    const seen = new Set(selected.map(family))
    for (const o of ranked) {
      const goal = family(o)
      if (!seen.has(goal)) { add(o); seen.add(goal) }
    }
  }
  for (const o of ranked) add(o)
  const extras = selected.filter(o => !original.includes(o))
  return { original, all, selected, extras, ratings: selected.map(o => rating.get(o)!) }
}
