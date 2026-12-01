/** A play is a contingent intention. It stores a target and a stopping
 * condition, never a script or handles from a hypothetical position. */
import { cards } from '../../catalog.ts'
import type { Action, Face, Server, View } from '../../types.ts'
import { classes, price, supports } from '../encounters.ts'
import { delayCore, lethalCore } from '../runner/core.ts'
import { runTarget } from '../runner/targets.ts'
import type { Context } from '../context.ts'
import { candidates } from './search.ts'

export type Intent =
  | { kind: 'raid'; lane: string; reserve: number; via?: string }
  | { kind: 'setup'; card: string; reserve: number }
  | { kind: 'bank'; goal: number }
  | { kind: 'score'; id: string; lane: string }
  | { kind: 'guard'; lane: string }
export type Option = { first: Action; intent?: Intent }
export type Track = { intent: Intent; turn: number; steps: number; fingerprint: string; started?: boolean }

const id = (x: Context, a: Action) => a.id ?? x.face(a.card)?.id ?? ''
const type = (x: Context, a: Action) => cards[id(x, a)]?.type
const safe = (a: Action) => !a.playWarning && !a.secondary && !a.dynamic
const remote = (s: Server) => s.id.startsWith('remote')
const adv = (f: Face) => f.counters?.advancement ?? 0
const cashRunner = ['sure_gamble', 'creative_commission', 'strike_fund']
const cashCorp = ['hedge_fund', 'government_subsidy', 'hansei_review', 'predictive_planogram', 'petty_cash']
function income(x: Context) {
  const v = x.v, list = v.side === 'runner' ? cashRunner : cashCorp
  const result = v.actions.filter(safe)
  return result.find(a => a.kind === 'ability' &&
      (id(x, a) === 'telework_contract' || id(x, a) === 'regolith_mining_license' ||
       (id(x, a) === 'coalescence' && (x.face(a.card)?.counters?.power ?? 0) > 1))) ??
    result.find(a => a.kind === 'play' && list.includes(id(x, a))) ??
    result.find(a => a.kind === 'credit')
}

function mark(v: View, i: Intent) {
  if (i.kind === 'bank' || i.kind === 'setup') return ''
  const s = v.servers.find(s => s.id === i.lane)
  return s ? [...s.root, ...s.ice].map(f => [f.uid, f.id, f.rezzed].join('/')).join(',') : ''
}
export function track(v: View, i: Intent): Track {
  return { turn: v.turn, intent: i, steps: 0, fingerprint: mark(v, i) }
}

function raid(x: Context, s: Server, reserve: number) {
  const { v } = x, r = v.runner
  const actions = v.actions.filter(safe)
  const direct = actions.find(a => a.kind === 'run' && a.server === s.id)
  if (!direct || !r.clicks || (r.tags && r.hand.length < 4 && r.clicks <= 2)) return
  const unknown = s.ice.filter(f => !f.id).length
  const blocked = s.ice.find(f => f.id && !Number.isFinite(price(x, f, s)))
  // Price a real visible obstacle before replacing the plan with a draw.
  // Never assume an install preserves all programs if the rig is full.
  if (blocked && r.clicks > 1) {
    const answer = actions.find(a => {
      const name = id(x, a)
      return a.kind === 'play' && classes[name] && supports(name, blocked) &&
        (cards[name].memory ?? 0) + (r.memory ?? 0) <= (r.maxMemory ?? 4)
    })
    if (answer) return answer
    const boomerang = actions.find(a => a.kind === 'play' && id(x, a) === 'boomerang')
    if (boomerang && !v.rig.some(f => f.id === 'boomerang')) return boomerang
  }
  const knownCost = s.ice.reduce((n, f) => n + (f.id ? Math.min(9, price(x, f, s)) : 0), 0)
  const need = Math.ceil(knownCost + Math.min(4, unknown * 2) + reserve)
  const event = actions.find(a => a.kind === 'play' && id(x, a) === 'overclock' &&
    (!a.runTargets || a.runTargets.includes(s.id)))
  if (r.credits < need && event && r.credits + 4 >= need) return event
  if (r.clicks > 1 && r.credits < need) return income(x)
  if (r.clicks > 1 && r.hand.length < 2 && r.deck) return actions.find(a => a.kind === 'draw')
  if (s.id === 'rd') {
    const conduit = actions.find(a => a.kind === 'ability' && id(x, a) === 'conduit')
    if (conduit) return conduit
  }
  return direct
}

function score(x: Context, intent: Extract<Intent, { kind: 'score' }>) {
  const { v } = x
  const agenda = v.servers.find(s => s.id === intent.lane)?.root.find(f => f.id === intent.id)
    ?? (intent.lane === 'new' ? v.servers.flatMap(s => s.root).find(f => f.id === intent.id) : undefined)
  if (agenda) {
    const offered = v.actions.find(a => a.card === agenda.uid && a.kind === 'score')
    if (offered) return offered
    return v.actions.find(a => a.kind === 'advance' && a.card === agenda.uid) ?? income(x)
  }
  return v.actions.find(a => safe(a) && a.kind === 'play' && a.server === intent.lane && id(x, a) === intent.id &&
    !(a.serverInstall?.required?.length))
}

// Reserve the credits for the next part of the turn. A draw or a damage
// trigger can remove the intended play, so resolve it against each new menu.
function setup(x: Context, i: Extract<Intent, { kind: 'setup' }>) {
  const r = x.v.runner
  if (!r.clicks || !r.hand.some(f => f.id === i.card) || delayCore(x, i.card)) return
  const play = x.v.actions.find(a => safe(a) && a.kind === 'play' && id(x, a) === i.card && !a.replaces?.length)
  const draw = x.v.actions.find(a => a.kind === 'draw')
  if (lethalCore(r, i.card, true)) return r.clicks > 1 && r.deck ? draw : undefined
  const cost = play?.creditCost ?? cards[i.card]?.cost ?? 0
  if (r.credits < cost + i.reserve && r.clicks > 1) {
    // Do not pay for a target with itself.
    const earn = income(x)
    if (earn && id(x, earn) !== i.card) return earn
  }
  return play
}

export function next(x: Context, intent: Intent): Action | undefined {
  const { v } = x
  if (intent.kind === 'setup') return setup(x, intent)
  if (intent.kind === 'bank') return v[v.side].credits < intent.goal ? income(x) : undefined
  if (intent.kind === 'score') return score(x, intent)
  const s = x.server(intent.lane)
  if (!s) return
  if (intent.kind === 'raid' && intent.via) {
    return v.actions.find(a => safe(a) && a.kind === 'play' && id(x, a) === intent.via &&
      (!a.runTargets || a.runTargets.includes(intent.lane)))
  }
  if (intent.kind === 'raid') return raid(x, s, intent.reserve)
  return v.actions.find(a => safe(a) && a.kind === 'play' && a.server === s.id && type(x, a) === 'ice' &&
    !(a.serverInstall?.required?.length)) ?? (v.corp.credits < 5 ? income(x) : undefined)
}

// Reconsider the line at each public window. Bail on changed targets,
// blocked actions or safety-critical replies. Routine access, encounter,
// damage prevention and scoring prompts still use the shared pilot.
export function follow(x: Context, tr: Track, standard: Action): Action | undefined {
  const { v } = x, intent = tr.intent
  if (v.turn !== tr.turn || v.active !== v.side || tr.steps > 5) return
  if (intent.kind === 'raid') {
    if (v.run) { tr.started = true; return }
    if (v.actions.some(a => a.pickPurpose === 'run')) {
      const dest = v.actions.find(a => a.pickPurpose === 'run' && (a.server === intent.lane || a.mode === intent.lane))
      if (dest) tr.started = true
      return dest
    }
    if (v.actions.some(a => a.pickPurpose === 'markIce')) {
      const target = x.server(intent.lane)?.ice?.slice().reverse().find(f => v.actions.some(a => a.card === f.uid))
      return v.actions.find(a => a.pickPurpose === 'markIce' && a.card === target?.uid)
    }
    if (tr.started || mark(v, intent) !== tr.fingerprint) return
  }
  if (v.phase !== 'action' || v.run || standard.kind === 'score' || standard.kind === 'remove-tag') return
  if (intent.kind === 'guard' && mark(v, intent) !== tr.fingerprint) return
  if (intent.kind === 'setup' && tr.started) return
  if (intent.kind === 'bank' && tr.steps >= 2) return
  if (intent.kind === 'score' && !v.corp.clicks && standard.kind !== 'end-turn') return
  return next(x, intent)
}

export function record(tr: Track, x: Context, a: Action) {
  if (x.v.phase === 'action') tr.steps++
  if (tr.intent.kind === 'setup' && a.kind === 'play' && id(x, a) === tr.intent.card) tr.started = true
  if (tr.intent.kind === 'raid') {
    if (a.kind === 'run' || ((a.kind === 'play' || a.kind === 'ability') && runTarget(id(x, a)))) tr.started = true
  }
}

// Never change the underlying bot's ordering. Include the standard action
// even when two options start with the same move and diverge a click later.
export function options(x: Context, best: Action, scores: Map<string, number>, width: number, plans: boolean) {
  const { v } = x
  const out: Option[] = [{ first: best }]
  const offered = v.actions.filter(a => safe(a) && (scores.get(a.key) ?? -100) > -50)
    .sort((a, b) => (scores.get(b.key) ?? 0) - (scores.get(a.key) ?? 0))
  function add(first?: Action, intent?: Intent) {
    if (!first || out.length >= width) return
    // A direct run has already committed its lane. No later step in the
    // raid plan survives encounter entry, so this equals the stock run.
    if (intent?.kind === 'raid' && first.kind === 'run') intent = undefined
    if (out.some(o => o.first.key === first.key && JSON.stringify(o.intent) === JSON.stringify(intent))) return
    out.push({ first, intent })
  }
  function offer(i: Intent) { add(next(x, i), i) }
  if (best.kind === 'score') return out
  if (plans) {
    if (v.side === 'runner') {
      // Reserve room for a high-ranked setup move before filling the menu
      // with alternative run destinations. Stock continuation can use that
      // move to pivot after a draw or an install.
      add(offered.find(a => a.key !== best.key && ['play', 'ability', 'draw', 'credit'].includes(a.kind)))
      const rank = (s: Server) => Math.max(...s.root.map(f =>
        (f.id && cards[f.id].type === 'agenda' ? 10 : 0) + adv(f) * 2 +
        (f.id && ['clearinghouse', 'la_costa_grid', 'magistrate_revontulet', 'public_health_portal'].includes(f.id) ? 3 : 0))) +
        (s.root.some(f => !f.id) ? x.agendaProbability(s) : 0)
      const top = v.servers.filter(s => remote(s) && s.root.length).sort((a, b) => rank(b) - rank(a))[0]
      if (top) {
        const reserve = top.root.some(f => f.id && cards[f.id].type !== 'agenda')
          ? Math.min(4, Math.max(0, ...top.root.map(f => cards[f.id ?? '']?.trash ?? 0))) : 0
        offer({ kind: 'raid', lane: top.id, reserve })
      }
      const preferred = v.rig.some(f => f.id === 'docklands_pass') || !v.corp.deck ? 'hq' : 'rd'
      offer({ kind: 'raid', lane: preferred, reserve: v.heist?.plan === 'paywall' ? 5 : 0 })
      if (v.runner.credits < 6) offer({ kind: 'bank', goal: 7 })
      offer({ kind: 'raid', lane: preferred === 'hq' ? 'rd' : 'hq', reserve: 0 })
    } else {
      const remoteAgenda = v.servers.find(s => s.root.some(f => f.id && cards[f.id].type === 'agenda'))
      const already = remoteAgenda?.root.find(f => f.id && cards[f.id].type === 'agenda')
      const offeredAgenda = offered.find(a => a.kind === 'play' && type(x, a) === 'agenda' && a.server)
      if (already && remoteAgenda) offer({ kind: 'score', id: already.id!, lane: remoteAgenda.id })
      else if (offeredAgenda) offer({ kind: 'score', id: id(x, offeredAgenda), lane: offeredAgenda.server! })
      const weak = v.servers.filter(s => ['rd', 'hq'].includes(s.id)).sort((a, b) => a.ice.length - b.ice.length)[0]
      if (remoteAgenda) offer({ kind: 'guard', lane: remoteAgenda.id })
      if (weak) offer({ kind: 'guard', lane: weak.id })
      if (v.corp.credits < 8) offer({ kind: 'bank', goal: 8 })
    }
  }
  if (v.side === 'runner') {
    for (const a of candidates(x, best, scores, width).slice(1)) add(a)
  } else {
    for (const a of offered) if (['play', 'advance', 'draw', 'credit', 'rez', 'ability'].includes(a.kind)) add(a)
  }
  return out
}
