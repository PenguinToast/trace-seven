import type { Effect, Flow, Game, Piece, Site } from '../../api.ts'
import { runCosts } from '../../run.ts'

type Filter = (site: Site, g: Game) => boolean
const any = () => true

// Quote only the first run, without evaluating a generator or looking at
// hidden cards. No fees are paid here. makeRun still offers each run cost.
function routes(filter: Filter, refund = 0, budget?: number): Effect['runTargets'] {
  return (g, clicks, credits = 0, blanksIdentities) => {
    const corp = g.activeCards('corp')
    const sources = blanksIdentities ? corp.filter(p => p !== g.corp.identity) : corp
    let available = budget
    return g.servers.filter(site => {
      if (!filter(site, g)) return false
      const cost = runCosts(g, site.id, sources)
      if (cost.clicks > g.runner.clicks - clicks + refund) return false
      return !cost.fee || cost.fee <= (available ??= g.money('runner') - credits)
    }).map(site => site.id)
  }
}

type RunChoice = {
  prompt?: string
  before?: Effect
  after?: Effect
  refund?: number
  budget?: number
  // Gateway events track eligible servers across redirects, and may
  // host credits as soon as the player names the server.
  eligible?: boolean
  hosted?: number
}

export function* run(g: Game, p: Piece, filter: Filter = any, choice: RunChoice = {}): Flow {
  const sites = g.servers.filter(s => filter(s, g))
  if (!sites.length) return
  const i = yield* g.choose(
    'runner', choice.prompt ?? 'Choose a server',
    sites.map(s => ({ value: s.id, label: s.label })), p, 'run',
  )
  if (choice.hosted) g.store(p, choice.hosted)
  const flags = choice.eligible ? Object.fromEntries(sites.map(s => ['eligible:' + s.id, 1])) : undefined
  yield* g.makeRun(sites[i].id, p, flags ? { flags } : undefined)
}

// Opt in when the first server can be chosen from public information.
// If playing a card reveals information first, use run() in its effect.
export function runOn(filter: Filter = any, choice: RunChoice = {}): Effect {
  const effect: Effect = function* (g, p) {
    if (choice.before) yield* choice.before(g, p)
    yield* run(g, p, filter, choice)
    if (choice.after) yield* choice.after(g, p)
  }
  effect.runTargets = routes(filter, choice.refund, choice.budget)
  return effect
}

export const freeRun = runOn()

export function runAt(id: string, before?: Effect, flags?: Record<string, number>): Effect {
  const effect: Effect = function* (g, p) {
    if (before) yield* before(g, p)
    yield* g.makeRun(id, p, flags ? { flags: { ...flags } } : undefined)
  }
  effect.runTargets = routes(s => s.id === id)
  return effect
}

export const runEvent = (filter?: Filter, hosted = 0) =>
  runOn(filter, { prompt: 'Choose a server to run', eligible: true, hosted })
