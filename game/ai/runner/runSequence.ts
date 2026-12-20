import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes } from '../breakerClasses.ts'
import { replySearch, type ReplyMove } from '../replySearch.ts'
import { remote, runServer, type Pick } from '../shared.ts'
import { closeRun, dominatesJack, runBoundary } from './boundary.ts'
import { breachGoal, knownRoots } from './breachGoals.ts'
import { chooseItinerary, matches, type Step, type Scope } from './itinerary.ts'
import { icePool } from './ice.ts'
import { launch, iceReplies, type Inventory, type Passage } from './passage.ts'
import { rezReplies } from './remoteOdds.ts'
import { opening, project, setup } from './setup.ts'
import { runOffers } from './setupTurn.ts'

const maxVisits = 3

type Position = {
  x: Context
  hidden: ReadonlyMap<string, number>
  visits: number
  carry?: Inventory
  run?: Passage
  entry?: Context
  unresolved?: string[]
}
// Include the whole projected view. Two trips with identical budgets
// can still have different legal continuations. Unchanged zones and
// history are shared references and don't need to be walked or copied.
function positionKey({ v, m }: Context) {
  const ids = new Map<unknown, number>(), shapes = new Map<string, number>()
  let serial = 0
  for (const zone of [v, m, v.runner, v.corp, v.servers, v.actions])
    for (const field of Object.values(zone))
      if (field && typeof field === 'object') ids.set(field, ++serial)
  function id(o: unknown): number {
    let n = ids.get(o)
    if (n !== undefined) return n
    if (!o || typeof o !== 'object') n = ++serial
    else {
      let key: string
      if (Array.isArray(o)) {
        key = '['
        for (const item of o) key += id(item) + ','
      } else if (o instanceof Map) {
        key = 'm'
        for (const [k, v] of o) key += id(k) + ':' + id(v) + ','
      } else if (o instanceof Set) key = 's' + id(Array.from(o))
      else {
        key = '{'
        for (const k in o) key += id(k) + ':' + id((o as Record<string, unknown>)[k]) + ','
      }
      n = shapes.get(key)
      if (!n) shapes.set(key, n = ++serial)
    }
    ids.set(o, n)
    return n
  }
  return ({ x, hidden, visits, carry, run, unresolved }: Position) => {
    // Merge alternative orders of runs and setup. Within one
    // traversal we can just walk the ice in order until we leave it.
    if (run) return
    return [visits, id(x.v), id(x.m), id(hidden), id(x.turnSetup), id(x.installBoost), x.projectedDraws,
      id(x.runBoost), id(carry), id(unresolved)].join('/')
  }
}

function hostPayoff(site: Server) {
  let payoff = 0
  for (const ice of site.ice) for (const tool of ice.hosted ?? []) {
    const h = !tool.suppressed && cardHints[tool.id!]?.passHost
    if (h) payoff += (h.credits ?? 0) + (h.clicks ?? 0) + Number(!!h.returnOnRepeat)
  }
  return payoff
}

function countersIncreased(f: Face, x: Context) {
  const next = x.face(f.uid)
  return next !== f && next?.counters && Object.entries(next.counters)
    .some(([k, n]) => n > (f.counters?.[k] ?? 0))
}

export function runSequence(x: Context, best: Pick): Pick {
  const { phase, run } = x.v
  const choosing = phase === 'choice' && !run && x.m.runGoal && x.v.focus?.id && !x.v.funding &&
    x.v.actions.some(a => a.pickPurpose === 'run' && !a.earlyAnswer)
  if (!x.opponent?.list || x.v.side !== 'runner' || x.v.active !== 'runner' ||
      (!choosing && (run ? phase !== 'movement' : !x.v.runner.clicks ||
        phase !== 'start-window' && phase !== 'action'))) return best
  x = knownRoots(x)
  const { v } = x, r = v.runner

  const goals = new Map<string, ReturnType<typeof breachGoal>>()
  function goal(id: string, via = '') {
    const key = id + '/' + via
    if (!goals.has(key)) goals.set(key, breachGoal(x, x.server(id)!, via))
    return goals.get(key)
  }
  let ceiling = 0, urgency = 0
  const threats = new Map<string, number>()
  for (const s of v.servers) {
    const g = goal(s.id)
    ceiling = Math.max(ceiling, g?.max ?? 0)
    if (remote(s) && g?.denial) threats.set(s.id, g.denial)
    urgency = Math.max(urgency, g?.denial ?? 0, Math.min(1, (g?.agenda ?? 0) * (g?.max ?? 0) / 18))
  }
  // Allocate work by what's at stake. A new pass or end-of-run
  // effect needn't also appear in a list of reasons to search.
  if (ceiling < 6) return best

  const moving = v.run && launch(x, x.server(v.run.server)!, v.runSource?.id)
  if (v.run && !moving) return best
  const root: Position = { x: moving?.x ?? x, hidden: icePool(x), visits: moving ? 1 : 0, run: moving }
  const blindHit = Math.max(0, ...[...root.hidden.keys()].map(id => cardHints[id]?.rezDamage?.net ?? 0))
  const gripNeeded = v.servers.reduce((n, s) => {
    const g = goal(s.id)
    if (!g?.max) return n
    let need = g.buffer
    for (const f of s.ice) {
      const id = f.id ?? f.seenId
      if (!f.rezzed) need += id ? cardHints[id]?.rezDamage?.net ?? 0 : blindHit
      need += cardHints[id!]?.passIce?.net ?? 0
    }
    return Math.max(n, need)
  }, 0)
  const exposure = new Map(v.servers.map(s =>
    [s.id, Math.max(0, ...[...threats].map(([id, p]) => id === s.id ? 0 : p))]))
  const coverage = [...new Set(x.breakers.map(f => classes[f.id!]).filter(Boolean))]

  // Price all clicks in the line, including setup. Temporary credits
  // expire. An income loop can't make a low-value access arbitrarily
  // valuable. Long-term rig development remains with the normal policy.
  function cost(node: Position) {
    const a = node.x.v
    return Math.max(0, 0.7 * (r.clicks - a.runner.clicks) + 0.38 * (r.credits - a.runner.credits) +
      0.45 * (r.hand.length - a.runner.hand.length) + 0.55 * (v.rig.length - a.rig.length) +
      2 * ((a.runner.tags ?? 0) - (r.tags ?? 0))) + 0.5 * node.visits +
      (node.x.breakers === x.breakers ? 0 :
        2 * coverage.filter(k => !node.x.breakers.some(f => classes[f.id!] === k)).length)
  }
  function target(id: string, via = '') {
    const g = goal(id, via)
    return g ? 2 * (g.ready + g.denial) + g.agenda : 0
  }
  function priority(t: Position) {
    let bonus = 0
    for (const s of t.x.v.servers) {
      const payoff = hostPayoff(s)
      if (payoff) bonus = Math.max(bonus, Math.min(3, payoff) + target(s.id))
    }
    return bonus - 0.4 * cost(t) + (t.run ? 2 + target(t.x.v.run!.server, t.run.via) : 0)
  }

  function* moves(t: Position, { immediate, visits = maxVisits, resources }: Scope): Generator<ReplyMove<Position, Step>> {
    const live = t === root, { x: board, run: p } = t
    if (p) {
      const forward = live ? v.actions.find(a => !a.secondary && a.kind === 'continue') : undefined
      if (p.phase !== 'stopped' && p.ahead && (!live || forward)) {
        const layer = board.server(board.v.run!.server)!.ice[p.ahead - 1]
        yield {
          move: { label: 'approach ' + (layer.id ?? layer.seenId ?? 'ice'), offer: forward && { action: forward } },
          priority: 3 + (t === root || t.entry === x ? 10 : 0),
          *observations() {
            for (const rez of rezReplies(p, t.hidden)) {
              if (rez === null) { yield undefined; return }
              let hidden = t.hidden
              if (rez && !layer.id && !layer.seenId) {
                const next = new Map(hidden), n = next.get(rez.id)! - 1
                if (n) next.set(rez.id, n)
                else next.delete(rez.id)
                hidden = next
              }
              for (const run of iceReplies(p, rez)) {
                if (!run) { yield undefined; return }
                yield { ...t, hidden, x: run.x, run }
              }
            }
          },
        }
      }
      const exits = runBoundary(p).map(b => ({
        b, paid: b.kind === 'access' ? goal(b.site, p.via)?.evaluate(b.x, b.budget, !!t.unresolved?.length) : undefined,
      }))
      for (const { b, paid } of exits) {
        if (t.unresolved?.includes(b.site)) continue
        if (b.kind === 'jack' && exits.some(({ b: other, paid: access }) => {
          const keep = access?.continue ? other.budget : access?.through
          return access?.safe && keep && dominatesJack(b, other, keep)
        })) continue
        const action = b.kind === 'jack' && live ? v.actions.find(a => a.kind === 'jack-out') : forward
        if (live && !action) continue
        const offer = action && { action, boundaryChoices: b.choices }
        const label = b.kind + ' ' + b.site
        if (b.kind === 'access') {
          // Compare to the actual consequences of going straight in.
          // If an obstacle is unpriced this comparison remains open.
          if (immediate && paid && (!paid.safe || paid.value === 0)) {
            yield { move: { label, offer, access: { server: b.site, visits: t.visits, win: 0, payoff: 0 } }, value: 0 }
            continue
          }
          if (!paid?.safe) continue
          if (paid.value > 0) yield {
            move: { label, offer, access: { server: b.site, visits: t.visits, win: paid.win, payoff: paid.value } },
            // No value in saving (or farming) resources after winning.
            value: paid.value - 0.25 * t.visits * paid.win -
              (cost({ ...t, x: b.x }) + 20 * (exposure.get(b.site) ?? 0)) * (1 - paid.win),
          }
          if (!paid.continue && !paid.through) continue
        }
        if (!immediate && t.visits < visits) yield {
          move: { label, offer },
          *observations() {
            const x = closeRun(b, paid?.through)
            if (!x || !x.v.runner.clicks) return
            // A free jack-out may still unlock a remote by visiting a
            // central. Otherwise skip exits with no persistent gain.
            if (t.entry && (b.kind === 'jack' || b.kind === 'stop')) {
              const from = t.entry.v, to = x.v, site = t.entry.server(b.site)!
              const unlock = !remote(site) && cardHints[v.corp.identity.id!]?.requiresCentralRun &&
                !from.servers.some(s => !remote(s) && t.entry!.m.runs?.[s.id])
              if (!unlock && !hostPayoff(site) && from.servers === to.servers &&
                  from.corp.credits <= to.corp.credits && from.runner.credits >= to.runner.credits &&
                  from.runner.hand.length >= to.runner.hand.length && from.runner.clicks >= to.runner.clicks &&
                  !from.rig.some(f => countersIncreased(f, x))) return
            }
            yield { ...t, x, carry: b.carry, run: undefined, entry: undefined,
              unresolved: paid?.through ? [...t.unresolved ?? [], b.site] : t.unresolved }
          },
        }
      }
      return
    }

    const offers = live && choosing ? v.actions.flatMap(a => {
      const site = a.pickPurpose === 'run' && !a.earlyAnswer && x.server(runServer(a))
      return site ? [{ site, via: v.focus!.id!, action: a }] : []
    }) : runOffers(board, live)
    for (const { site, via, action } of offers) {
      if (resources && !resources.has('visit/' + site.id)) continue
      if (t.unresolved?.includes(site.id)) continue
      const g = goal(site.id, via), payoff = hostPayoff(site)
      if (t.visits + 1 === visits && !g?.max) continue
      yield {
        move: { label: (via || 'run') + ' ' + site.id, resource: 'visit/' + site.id,
          offer: action && { action, breachServer: site.id } },
        priority: 1 + target(site.id, via) + payoff + (live && g?.max ? 10 : 0),
        *observations() {
          const run = launch(board, site, via, t.carry)
          if (run) yield { ...t, x: run.x, visits: t.visits + 1, run, entry: board }
        },
      }
    }
    if (immediate || live && choosing || board.v.runner.clicks <= 0 && board.v.phase !== 'start-window') return
    const start = opening(board)
    for (const move of setup(board, 'turn')) {
      const { action } = move
      if (live && (!action || !v.actions.includes(action))) continue
      const paid = move.step(start)
      if (!paid) continue
      for (const s of move.resolve?.(start, paid) ?? [paid]) {
        if (s.credits < 0 || s.clicks < 1 || s.grip < 0) continue
        const choice = s.bindings?.[action?.card!]
        const f = board.face(choice?.target ?? s.installed[0])
        const resource = action?.id ?? board.face(move.source)?.id ?? f?.id
        if (resource && resources && !resources.has(resource)) continue
        const h = cardHints[f?.id!]
        const site = choice?.server ?? (choice?.card &&
          board.v.servers.find(t => t.ice.some(i => i.uid === choice.card))?.id)
        yield {
          move: { label: [move.label, choice?.target && f?.id, site].filter(Boolean).join(' '), resource,
            offer: action && { action, installChoice: choice } },
          priority: (h?.passHost || h?.jackIncome || h?.breakerBankOnSuccess ? 3 : 0) +
            (site ? target(site) : 0) + 4 * Number(s.grip > start.grip && start.grip < gripNeeded) +
            2 * Number(!!start.start && !s.start),
          *observations() { yield { ...t, x: project(board, s) } },
        }
      }
    }
  }
  const key = positionKey(x)
  return chooseItinerary(x, best, (scope, limit, sufficient) => {
    const options = { ...scope, visits: Math.min(maxVisits, scope.visits ?? maxVisits) }
    function* constrained(t: Position) {
      if (!scope.incumbent || t !== root) yield* moves(t, options)
      // The incumbent may start with a source outside the witness.
      else for (const edge of moves(t, { ...options, resources: undefined }))
        if (matches(edge.move.offer, best)) yield edge
    }
    return replySearch(root, { key, moves: constrained, priority, limit, sufficient })
  }, ceiling, urgency >= 0.6 ? 384 : urgency >= 0.15 || x.m.runGoal ? 96 : 32)
}
