import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes } from '../breakerClasses.ts'
import { replySearch, type ReplyMove } from '../replySearch.ts'
import { hasRootRezzes, rootRezzes } from '../serverSteal.ts'
import { successSite } from '../runEconomy.ts'
import { remote, runServer, type Pick } from '../shared.ts'
import { closeRun, dominatesJack, finalTrash, runBoundary, traceReplies, type Boundary } from './boundary.ts'
import { costOfFinishing, exitComparison } from './exitComparison.ts'
import { freeAccess } from './freeAccess.ts'
import { finishBreach, firstSuccessLook } from './finishBreach.ts'
import { winningValue, breachGoal, knownBoard, accountForReveals, survivesReply, type BreachValue, type Receipt } from './breachGoals.ts'
import { chooseItinerary, matches, type Step } from './itinerary.ts'
import { icePool } from './ice.ts'
import { launch, iceReplies, projectRun, type Inventory, type Passage } from './passage.ts'
import { rezReplies } from './remoteOdds.ts'
import { opening, project, setup } from './setup.ts'
import { runOffers } from './setupTurn.ts'

const maxVisits = 3

export type Position = {
  x: Context
  hidden: ReadonlyMap<string, number>
  visits: number
  carry?: Inventory
  run?: Passage
  entry?: Context
  collected?: { last: string; benefit: number; incentive: number }
  belief?: Context
  reached?: Boundary[]
  looked?: string[]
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
  return ({ x, hidden, visits, carry, run, collected }: Position) => {
    // Merge alternative orders of runs and setup. Within one
    // traversal we can just walk the ice in order until we leave it.
    if (run) return
    return [visits, id(x.v), id(x.m), id(hidden), id(x.turnSetup), id(x.installBoost), x.projectedDraws,
      id(x.runBoost), id(carry), id(collected), id(x.rd), id(x.opponent?.held)].join('/')
  }
}

// The fast pass, the joint search and the comparison with the current
// recommendation ask about the same physical moves. Replay their
// consequences lazily, only within this decision.
export type Edge = ReplyMove<Position, Step> & { needs?: number; mode?: 'joint' | 'direct' | 'prep' | 'bound' }
function remember<T>(replies: () => Generator<T>) {
  const known: T[] = []
  let rest: Generator<T> | undefined, done = false
  return function* () {
    for (let i = 0; ; i++) {
      if (i === known.length) {
        if (done) return
        rest ??= replies()
        const result = rest.next()
        if (result.done) { done = true; return }
        known.push(result.value)
      }
      yield known[i]
    }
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

export function runSequence(x: Context, best: Pick, options?: Pick[]): Pick {
  const { phase, run } = x.v
  const choosing = phase === 'choice' && !run && x.m.runGoal && x.v.focus?.id && !x.v.funding &&
    x.v.actions.some(a => a.pickPurpose === 'run' && !a.earlyAnswer)
  const access = x.v.accessing
  const leave = phase === 'access' && run && x.v.runner.clicks && access?.total && access.index === access.total &&
    best.action.access === 'trash' && !best.action.accessSource && best.action.poolAfter! < x.v.runner.credits &&
    x.v.actions.find(a => a.access === 'leave')
  if (!x.opponent?.list || x.v.side !== 'runner' || x.v.active !== 'runner' ||
      (!choosing && !leave && (run ? phase !== 'movement' : !x.v.runner.clicks ||
        phase !== 'start-window' && phase !== 'action'))) return best
  // At turn start the next action can plan from the updated board.
  // A forced Continue during a run can still plan a later access choice.
  if (phase === 'start-window' && x.v.actions.length === 1 && best.action.kind === 'continue') return best
  x = knownBoard(x)
  const { v } = x, r = v.runner
  // The last card can leave a remote before paid priority closes.
  // Keep ranking those legal offers, but there is no route left to plan.
  const attacked = v.run && x.server(v.run.server)
  if (v.run && !attacked) return best

  const beliefs = new WeakMap<Context, Map<string, ReturnType<typeof breachGoal>>>()
  function goal(id: string, via = '', from = x) {
    let goals = beliefs.get(from)
    if (!goals) beliefs.set(from, goals = new Map())
    const key = id + '/' + via
    if (!goals.has(key)) goals.set(key, breachGoal(from, from.server(id)!, via))
    return goals.get(key)
  }
  let ceiling = 0, urgency = 0
  let tactical = !!x.m.runGoal
  const threats = new Map<string, number>()
  for (const s of v.servers) {
    const g = goal(s.id)
    // Before spending a basic click on a known trash, check whether an
    // event or another setup pays for it. Keep a profitable event the
    // ordinary pilot already found unless the score or a prior plan is at stake.
    if (g?.objective === 'score' || g?.objective === 'trash' &&
        best.action.kind === 'run' && best.action.server === s.id) tactical = true
    ceiling = Math.max(ceiling, g?.max ?? 0)
    if (remote(s) && g?.denial) threats.set(s.id, g.denial)
    urgency = Math.max(urgency, g?.denial ?? 0, Math.min(1, (g?.agenda ?? 0) * (g?.max ?? 0) / 18))
  }
  // Allocate work by what's at stake. A new pass or end-of-run
  // effect needn't also appear in a list of reasons to search.
  // The ordinary pilot prices speculative attacks and rig development.
  // Spend multi-run search on a concrete prize or race. In particular,
  // a theoretical full-deck access width alone doesn't justify a detour.
  if (ceiling < 6) return best
  if (leave && !x.m.runGoal && ceiling < winningValue) return best

  const moving = attacked && launch(x, attacked, v.runSource?.id)
  if (v.run && !moving) return best
  // At the final exit even an uncertain second access can be worth
  // protecting from a compulsory trash, damage or another success cost.
  const exit = moving && !moving.ahead && v.actions.some(a => a.kind === 'jack-out')
  if (!tactical && !exit) return best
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
  const coverage = [...new Set(x.breakers.map(f => classes[f.id!]).filter(Boolean))]

  // Price all clicks in the line, including setup. Temporary credits
  // expire. An income loop can't make a low-value access arbitrarily
  // valuable. Long-term rig development remains with the normal policy.
  function cost(node: Position, left?: Receipt['left']) {
    const a = node.x.v
    return Math.max(0, 0.7 * (r.clicks - (left?.clicks ?? a.runner.clicks)) + 0.38 * (r.credits - (left?.cash ?? a.runner.credits)) +
      0.45 * (r.hand.length - (left?.hand ?? a.runner.hand.length)) + 0.55 * (v.rig.length - a.rig.length) +
      2 * ((a.runner.tags ?? 0) - (r.tags ?? 0))) + 0.5 * (node.visits - root.visits) +
      (node.x.breakers === x.breakers ? 0 :
        2 * coverage.filter(k => !node.x.breakers.some(f => classes[f.id!] === k)).length)
  }
  function target(id: string, via = '') {
    // A projected installation can create a remote absent at the root.
    if (!x.server(id)) return 0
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

  function terminal(t: Position, site: string, move: Step, take?: BreachValue) {
    const points = t.x.v.runner.points, won = points >= r.goal
    const outcomes: Receipt[] = take?.receipts ?? [{ p: 1, win: won, value: 0 }]
    let other = 0
    for (const [id, p] of threats) if (!take || id !== site) {
      const now = t.belief ? goal(id, '', t.belief)?.denial ?? p : p
      if (now > other) other = now
    }
    function progress(hit: Receipt) {
      if (hit.win) return winningValue
      if (!t.collected) return Math.min(40, hit.value)
      // Points and denied scores accumulate. Pay only one strategic
      // bonus for taking the initiative, even across several sites.
      const extra = Math.max(0, t.collected.incentive - (hit.incentive ?? 0))
      return Math.min(40, hit.value + t.collected.benefit + points - r.points + extra)
    }
    function score(hit: Receipt) {
      if (hit.win) return winningValue - 0.25 * t.visits
      // If they score out, points short of a win and cash left for
      // next turn both lose their value.
      const danger = Math.max(other, hit.uncontested ?? 0)
      return (progress(hit) - cost(t, hit.left)) * (1 - danger) - 20 * danger
    }
    // Keep this on the same absolute scale as a move recommended
    // outside the search. "Better than conceding" would give every
    // blind run a bonus whenever the Corp threatened to score out.
    let value = 0, payoff = 0
    for (const hit of outcomes) {
      value += hit.p * score(hit)
      payoff += hit.p * progress(hit)
    }
    const win = take?.win ?? Number(won)
    return { value, move: { ...move, access: { server: site, visits: t.visits, win, payoff } } }
  }

  function* afterAccess(t: Position, b: Boundary) {
    // At this point the Runner has seen the rezzes and costs on the
    // way in. A revealed or already located copy cannot turn up here.
    const g = goal(b.site, b.via, accountForReveals(b.x))
    if (!g || cardHints[b.via]?.alternateAccess) { yield { state: undefined, probability: 1 }; return }
    let accounted = 0
    for (const sample of g.samples(b.budget)) {
      if (!sample) { yield { state: undefined, probability: accounted < 1 ? 1 - accounted : 1 }; return }
      const { probability } = sample
      accounted += probability
      const done = finishBreach(b, sample.cards, g)
      if (!done) { yield { state: undefined, probability }; continue }
      const { x: next, benefit, incentive } = done, prior = t.collected
      const state: Position = { visits: t.visits, x: next, belief: next, hidden: icePool(next), carry: b.carry,
        collected: { last: b.site, benefit: benefit + (prior?.benefit ?? 0),
          incentive: Math.max(incentive, prior?.incentive ?? 0) } }
      yield { state, probability }
    }
  }

  let atRoot: Parameters<typeof costOfFinishing>[0] | undefined
  function* moves(t: Position): Generator<Edge> {
    const live = t === root, { x: board, run: p } = t
    if (live && p && leave) {
      for (const { action, b } of finalTrash(p, best.action, leave)) {
        const closed = closeRun(b)
        if (!closed) continue
        const x = accountForReveals(closed)
        yield { move: { label: action.access! + ' ' + v.focus!.id, offer: { action } },
          *observations() { yield { ...t, x, belief: x, carry: b.carry, run: undefined } } }
      }
      return
    }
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
                // A faceup defense left Archives. The old breach estimate
                // has neither the new upgrade nor the reduced discard.
                const belief = run.x.roots.length > board.roots.length ? accountForReveals(run.x) : t.belief
                yield { ...t, hidden, belief, x: run.x, run }
              }
            }
          },
        }
      }
      const site = successSite(board.v, board.server(board.v.run!.server)!, p.via)
      const resolved = board.rootRezzesResolved === site.id
      const rezzes = !t.reached && !resolved && !p.ahead && p.phase !== 'stopped' && hasRootRezzes(site)
        ? rootRezzes(board, site, p.corp) : []
      const respond = !rezzes || rezzes.length > 1
      if (respond && (!live || forward)) yield {
        move: { label: 'arrive ' + site.id, offer: forward && { action: forward } },
        *observations() {
          if (!rezzes) { yield undefined; return }
          for (const row of rezzes) {
            const x = projectRun({ ...board, rootRezzesResolved: site.id }, { ...board.v,
              corp: { ...board.v.corp, credits: row.bank },
              servers: board.v.servers.map(s => s === site ? row.site : s) })
            yield { ...t, x, run: { ...p, x, corp: row.bank } }
          }
        },
      }
      const bids: Boundary[] = []
      const choices = t.reached ?? runBoundary(p, respond ? undefined : bids)
      for (const b of bids) if (!live || forward) yield {
        mode: 'joint', priority: target(b.site, b.via),
        move: { label: 'trace ' + b.site, offer: forward && { action: forward, boundaryChoices: b.choices } },
        *observations() {
          for (const { x, options } of traceReplies(p, b))
            yield { ...t, x, reached: options }
        },
      }
      // Jack out before the final rez window, never after seeing its
      // result. A declined card can be rezzed again on a later visit.
      const exits = choices.filter(b => b.kind === 'jack' ? !resolved : !respond).map(b => ({
        b, paid: b.kind === 'access' ? goal(b.site, p.via, t.belief)?.evaluate(b.x, b.budget) : undefined,
      }))
      if (live && !p.ahead) atRoot = exits
      if (!respond && !p.ahead && exits.every(({ b }) => b.kind === 'jack')) {
        // Arrival itself may be unpriced.
        yield { mode: 'bound', move: { label: 'arrive', offer: forward && { action: forward } },
          *observations() { yield undefined } }
      }
      for (const { b, paid } of exits) {
        if (b.kind === 'jack' && exits.some(({ b: other, paid: access }) => {
          return access?.safe && dominatesJack(b, other, access.continue ? other.budget : undefined)
        })) continue
        const action = b.kind === 'jack' && live ? v.actions.find(a => a.kind === 'jack-out') : forward
        if (live && !action) continue
        const offer = action && { action, boundaryChoices: b.choices }
        const label = b.removed ? 'trash ' + b.removed : b.kind + ' ' + b.site
        if (t.visits < maxVisits && b.budget.clicks && (b.kind === 'access' || b.kind === 'reward')) {
          const pile = firstSuccessLook(b.x, t.looked)
          if (pile) yield {
            mode: 'joint', needs: t.visits + 1, move: { label: 'look at ' + pile, offer },
            *chance() {
              const from = accountForReveals(b.x), g = goal(pile, '', from)
              if (!g) { yield { probability: 1, state: undefined }; return }
              for (const o of g.samples(b.budget, true)) {
                const id = o?.cards[0]?.id
                if (!id) { yield { probability: 1, state: undefined }; return }
                const hand = from.opponent?.held ?? []
                const next = pile === 'rd' ? { ...from, rd: [id, ...from.rd?.slice(1) ?? []] } :
                  accountForReveals(from, hand.includes(id) ? hand : [...hand, id])
                yield { probability: o!.probability, state: {
                  ...t, x: next, belief: next, hidden: icePool(next), reached: [{ ...b, x: next }],
                  looked: [...t.looked ?? [], pile] } }
              }
            },
          }
        }
        if (b.kind === 'access') {
          if (!paid || paid.unresolved)
            yield { mode: 'bound', move: { label, offer }, *observations() { yield undefined } }
          else if (!paid.safe)
            yield { mode: 'bound', ...terminal({ ...t, x: b.x }, b.site, { label, offer }, paid) }
          // Compare to the actual consequences of going straight in.
          // If an obstacle is unpriced this comparison remains open.
          if (paid && (!paid.safe || paid.value === 0)) {
            yield { mode: 'direct', move: { label, offer, access: { server: b.site, visits: t.visits, win: 0, payoff: 0 } }, value: 0 }
          }
          if (paid?.safe && paid.value > 0)
            yield terminal({ ...t, x: b.x }, b.site, { label, offer }, paid)
          if (t.visits < maxVisits && b.budget.clicks && !paid?.continue) {
            const prize = { mode: 'joint' as const, needs: t.visits + 1, move: { label, offer }, priority: target(b.site, b.via) }
            // With a chosen facedown discard, don't rely on the Corp
            // to have discarded an average sample of its deck.
            if (b.site === 'archives') yield { ...prize, *observations() {
              for (const o of afterAccess(t, b)) yield o.state
            } }
            else yield { ...prize, chance: () => afterAccess(t, b) }
          }
          if (!paid?.safe || !paid.continue) continue
        }
        if (t.visits < maxVisits) yield {
          mode: 'prep', needs: t.visits + 1,
          move: { label, offer },
          *observations() {
            const x = closeRun(b)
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
            yield { ...t, x, belief: b.removed ? accountForReveals(x) : t.belief,
              carry: b.carry, run: undefined, entry: undefined, reached: undefined }
          },
        }
      }
      return
    }

    if (t.collected) {
      const { runner } = board.v, win = runner.points >= runner.goal
      const stop = terminal(t, t.collected.last, { label: win ? 'win' : 'finish' })
      yield win || survivesReply(board, runner.hand.length, runner.credits, runner.clicks, runner.points)
        ? stop : { mode: 'bound', ...stop }
      if (win || t.visits >= maxVisits || !runner.clicks) return
    }
    const offers = live && choosing ? v.actions.flatMap(a => {
      const site = a.pickPurpose === 'run' && !a.earlyAnswer && x.server(runServer(a))
      return site ? [{ site, via: v.focus!.id!, action: a }] : []
    }) : runOffers(board, live)
    for (const { site, via, action } of offers) {
      const g = goal(site.id, via, t.belief), payoff = hostPayoff(site)
      yield {
        needs: t.visits + (g?.max ? 1 : 2),
        move: { label: (via || 'run') + ' ' + site.id, resource: 'visit/' + site.id,
          offer: action && { action, breachServer: site.id } },
        priority: 1 + target(site.id, via) + payoff + (live && g?.max ? 10 : 0),
        *observations() {
          const run = launch(board, site, via, t.carry)
          if (run) yield { ...t, x: run.x, visits: t.visits + 1, run, entry: board }
        },
      }
    }
    if (live && choosing || board.v.runner.clicks <= 0 && board.v.phase !== 'start-window') return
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
        const h = cardHints[f?.id!]
        const site = choice?.server ?? (choice?.card &&
          board.v.servers.find(t => t.ice.some(i => i.uid === choice.card))?.id)
        yield {
          mode: 'prep', needs: t.visits + 1,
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
  const key = positionKey(x), cache = new WeakMap<Position, Edge[]>()
  function edges(t: Position) {
    let list = cache.get(t)
    if (list) return list
    list = []
    cache.set(t, list)
    const { runner, rig, run } = t.x.v
    const situation = (run ? run.server + '/' + t.run?.ahead : t.visits) + '/' +
      runner.clicks + '/' + rig.length + '/' + runner.hand.length
    for (const edge of moves(t)) {
      if (!t.run && !edge.move.access) edge.move.afterVisit = t.visits
      edge.move.situation = situation
      if ('observations' in edge) edge.observations = remember(edge.observations)
      if ('chance' in edge) edge.chance = remember(edge.chance)
      list.push(edge)
    }
    return list
  }

  const beatsStaying = exitComparison(root, key, edges)
  let joint = false
  const chosen = chooseItinerary(x, best, (scope, limit, sufficient) => {
    const visits = Math.min(maxVisits, scope.visits ?? maxVisits)
    if (scope.explore && !scope.incumbent && !joint) return { pops: 0 }
    function* constrained(t: Position) {
      const live = t === root, resources = live && scope.incumbent ? undefined : scope.resources
      for (const edge of edges(t)) {
        if (edge.needs && edge.needs > visits) continue
        if (edge.mode === 'bound') continue
        if (edge.mode === 'joint') {
          joint = true
          if (!scope.explore || scope.immediate) continue
        }
        if (scope.immediate ? edge.mode === 'prep' : edge.mode === 'direct') continue
        if (live && scope.first && edge.move.offer?.action !== scope.first) continue
        if (live && scope.incumbent && !matches(edge.move.offer, best)) continue
        const { resource, label, situation } = edge.move
        if (resource && resources && !resources.has(resource)) continue
        if (!live && scope.guide?.has(label)) {
          const boost = scope.guide.has(situation + '/' + label) ? 100 : 20
          yield { ...edge, priority: (edge.priority ?? 0) + boost }
        } else yield edge
      }
    }
    return replySearch(root, { key, moves: constrained, priority, limit, sufficient })
  }, (plan, stay, visits, pricedJack) => {
    // With a specific flatline risk, stay only on a priced safe line.
    // Also respect a cost-saving exit that was preferred even before
    // considering additional steals through uncertain accesses.
    const sacrifice = atRoot && costOfFinishing(atRoot)
    if (sacrifice === 'survival' || pricedJack && sacrifice === 'resources') return true
    return beatsStaying(plan, stay, visits)
  }, winningValue, urgency >= 0.6 ? 384 : urgency >= 0.15 || x.m.runGoal ? 96 : 32, options)

  if (moving && !moving.ahead && chosen.action.kind === 'jack-out') {
    // A large pile can exceed the enumeration budget. If outcomes
    // can only reveal cards or win, ignorance has no strategic value.
    const exits = runBoundary(moving), jack = exits.find(b => b.kind === 'jack')
    const forward = v.actions.find(a => a.kind === 'continue' && !a.secondary)
    if (forward && jack && exits.some(b => freeAccess(jack, b))) {
      const itinerary = chosen.itinerary
      return { action: forward, score: chosen.score,
        reason: 'You can check this server without giving up the next run.',
        itinerary: itinerary && { ...itinerary, changed: forward.key !== best.action.key },
        sequence: itinerary && ['access ' + jack.site, ...chosen.sequence!.slice(1)] }
    }
  }
  return chosen
}
