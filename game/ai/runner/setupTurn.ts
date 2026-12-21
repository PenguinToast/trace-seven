import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { activeBreakers } from '../encounters.ts'
import type { Move } from '../search.ts'
import { counters, remote, spec } from '../shared.ts'
import { coreCost } from './core.ts'
import { heapLocked } from './grinder.ts'
import { installExtra, installOptions, routeTool } from './installEffects.ts'
import { installPrice } from './programs.ts'
import type { State } from './setup.ts'
import { suitable } from './targets.ts'

type RouteOffer = { site: Server; via: string; action?: Action }

// Launch prices server tolls and click refunds against the new balance.
// At the root only the actual menu can authorize the first step.
export function* runOffers(x: Context, live: boolean): Iterable<RouteOffer> {
  const { v, m } = x, r = v.runner, id = v.corp.identity
  if (v.run || v.phase !== 'action' || !r.clicks) return
  const central = !!(m.runs?.hq || m.runs?.rd || m.runs?.archives)
  const requires = !id.suppressed && cardHints[id.id!]?.requiresCentralRun ||
    x.roots.some(t => t.rezzed && !t.suppressed && cardHints[t.id!]?.requiresCentralRun)
  const sites = v.servers.filter(site => live || !(remote(site) && requires && !central) &&
    !site.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.locksRemoteUntilHQ))
  const menu = v.actions.some(a => a.kind === 'credit')
  for (const site of sites) {
    const a = v.actions.find(a => a.kind === 'run' && a.server === site.id)
    // If ordinary clicks were offered, absence of a free basic run
    // is evidence of a lock. A changed bank can reopen a taxed site.
    const taxed = cardHints[id.id!]?.runEntry ||
      site.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.serverTax)
    if (a || !live && (!menu || taxed)) yield { site, via: '', action: live ? a : undefined }
  }
  const seen = new Set<string>()
  for (const f of r.hand) {
    const via = f.id
    if (!via || seen.has(via) || !cards[via].subtypes.includes('run') || coreCost(via)) continue
    const a = v.actions.find(a => a.kind === 'play' && a.card === f.uid && !a.secondary && !a.earlyAnswer)
    const h = cardHints[via]
    if (a?.playWarningMessage || !a && (live || !h?.runDestination)) continue
    if (!live && (h?.firstAction || h?.conditionalPlay)) continue
    const clicks = cards[via].subtypes.includes('double') ? 2 : cards[via].subtypes.includes('triple') ? 3 :
      1 + (h?.extraPlayClicks ?? 0)
    if ((a?.clickCost ?? clicks) > r.clicks || (a?.creditCost ?? 0) > r.credits) continue
    seen.add(via)
    for (const site of sites) {
      if (!suitable(x, via, site) || a && !a.runTargets?.includes(site.id)) continue
      if (!a && h?.runDestination !== 'any' && h?.runDestination !== site.id) continue
      yield { site, via, action: live ? a : undefined }
    }
  }
}

function trashedProgram(x: Context) {
  if (x.turnSetup?.programTrashed) return true
  const events = x.v.events ?? []
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i]
    if (e.kind === 'turn') break
    if (e.kind === 'trash' && e.side === 'runner' && e.zone === 'installed' && cards[e.id!]?.type === 'program')
      return true
  }
  return false
}

// Only an offered effect can consume its source. Pick the sacrifice
// first: its own copy can become both the heap target and a fresh host binding.
function restores(x: Context, action: Action): Move<State>[] {
  const { v } = x
  const source = action.card!, hint = cardHints[action.id!]
  const swap = action.kind === 'play' && hint?.swapInstalled === 'program'
  const chip = action.kind === 'ability' && (hint?.installHeapProgram || hint?.heapSwapDiscount !== undefined)
  if (!source || !swap && !chip || action.secondary || action.earlyAnswer || heapLocked(x)) return []
  const sacrifice = swap || hint?.heapSwapDiscount !== undefined && !trashedProgram(x)
  const payments = sacrifice ? v.rig.filter(t =>
    t.id && !t.facedown && !t.hosted?.length && spec(t).type === 'program') : [undefined]
  const pool = swap ? v.runner.discard.concat(v.runner.hand) : v.runner.discard
  const moves: Move<State>[] = []
  for (const old of payments) {
    const discount = swap && old ? spec(old).cost ?? 0 : hint?.heapSwapDiscount ?? 0
    const rig = v.rig.filter(t => t !== old && t.uid !== source)
    const board = { ...x, v: { ...v, rig } }
    for (const f of old ? [...pool, old] : pool) {
      const id = f.id
      if (!id || spec(f).type !== 'program' || !routeTool(id, true) || coreCost(id) ||
          cardHints[id]?.conditionalPlay || spec(f).unique && rig.some(t => t.id === id)) continue
      const cost = Math.max(0, (x.turnSetup?.installed ? spec(f).cost ?? 0 : installPrice(board.v, id)) - discount)
      const memory = (spec(f).memory ?? 0) - (old ? spec(old).memory ?? 0 : 0)
      const paid = old ? [source, old.uid] : [source]
      let options: ReturnType<typeof installOptions> | undefined
      moves.push({ action, source, label: action.id!, step(s) {
        if (paid.some(uid => s.spent.includes(uid)) || s.installed.includes(f.uid) ||
            s.memory + memory > (v.runner.maxMemory ?? 4)) return
        return { ...s, spent: s.spent.concat(paid), installed: [...s.installed, f.uid],
          grip: s.grip - Number(swap) - Number(v.runner.hand.includes(f)),
          clicks: s.clicks - (action.clickCost ?? Number(swap)), memory: s.memory + memory,
          credits: s.credits - (action.creditCost ?? 0) - cost }
      }, resolve(_, s) {
        options ??= installOptions(board, f)
        return options.map(choice => ({ ...s, credits: s.credits - installExtra(f, choice),
          bindings: { ...s.bindings, ...(choice && { [f.uid]: choice }),
            [source]: { ...choice, target: f.uid, sacrifice: old?.uid } } }))
      } })
    }
  }
  return moves
}

// In a forecast, leaving a window or a run opens a new action menu.
// No hypothetical action can serve as the first real offer.
function futureMenu(x: Context): Context {
  const { v } = x
  const actions = [...v.actions]
  const preview = (kind: string, f?: Face): Action => ({ key: '', kind, label: kind, id: f?.id, card: f?.uid })
  for (const kind of ['credit', 'draw']) if (!actions.some(a => a.kind === kind)) actions.push(preview(kind))
  for (const f of v.runner.hand) if (f.id && !cardHints[f.id]?.conditionalPlay && !cardHints[f.id]?.firstAction &&
      !spec(f).subtypes.some(t => t === 'double' || t === 'triple') && !cardHints[f.id]?.extraPlayClicks &&
      !actions.some(a => a.kind === 'play' && a.card === f.uid)) actions.push(preview('play', f))
  return { ...x, v: { ...v, actions } }
}

// Turn planning reopens the moves at each node. The offered paid
// abilities survive priority, but the pass itself costs no clicks.
export function prepareTurn(x: Context, ordinary: (x: Context) => Move<State>[]) {
  const start = x.v.phase === 'start-window'
  const next = x.turnSetup?.futureMenu ? futureMenu(x) : x
  const moves = ordinary(next).filter(m => !start || m.action?.kind === 'ability')
  for (const a of x.v.actions) if (a.kind === 'ability' || !start && a.kind === 'play')
    moves.push(...restores(x, a))
  if (start) {
    const action = x.v.actions.find(a => a.kind === 'continue' || a.kind === 'pass')
    if (action) moves.push({ action, label: 'continue', step: s => ({ ...s, start: false }) })
  }
  return moves.map(move => ({ ...move, action: move.action?.key ? move.action : undefined,
    step(s: State) { return move.step({ ...s, turn: true }) } }))
}

export function updateTurn(x: Context, s: State, next: Context): Context {
  const pass = x.v.phase === 'start-window' && !s.start
  const used = new Set([...s.installed, ...s.spent])
  const spent = s.spent.map(uid => x.face(uid)).filter((f): f is Face => !!f?.id)
  const discard = used.size ? [...next.v.runner.discard, ...spent].filter(f => !s.installed.includes(f.uid))
    : next.v.runner.discard
  const rig = !Object.keys(s.activations).length ? next.v.rig : next.v.rig.map(f => {
    const n = s.activations[f.uid]
    if (!n) return f
    const h = cardHints[f.id!]
    const counts = { ...f.counters }
    if (!h?.powerIncome && !h?.economyAction?.repeat) used.add(f.uid)
    if (h?.powerIncome) counts.power = counters(f, 'power') - n
    else if (h?.economyAction?.fromCounters) counts.credit = counters(f, 'credit') - n * h.economyAction.credits
    return { ...f, counters: counts }
  })
  const v = { ...next.v, rig, runner: { ...next.v.runner, discard },
    ...(pass && { phase: 'action' as const, window: undefined }),
    actions: !used.size && !pass ? next.v.actions :
      next.v.actions.filter(a => !used.has(a.card ?? '') && (!pass || a.kind === 'ability')) }
  const turnSetup = { ...x.turnSetup, basic: s.basic, futureMenu: pass || x.turnSetup?.futureMenu,
    installed: x.turnSetup?.installed || s.installed.length > 0,
    programTrashed: x.turnSetup?.programTrashed || spent.some(f => spec(f).type === 'program') }
  return { ...next, v, turnSetup, breakers: rig === next.v.rig ? next.breakers : activeBreakers(v),
    face: uid => rig.find(f => f.uid === uid) ?? next.face(uid) }
}
