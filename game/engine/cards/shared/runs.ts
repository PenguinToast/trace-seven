import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName, type Message } from '../../messages.ts'
import { orderAs, type Effect, type Flow, type Game, type Piece, type Site } from '../../api.ts'
import { publicCard } from '../../projection.ts'
import { runCosts } from '../../run.ts'
import { central } from '../../state.ts'

type Filter = (site: Site, g: Game) => boolean
const any = () => true

// Commit the caption together with the bypass, while the encountered ice
// is still public. Reactions (e.g. Capybara) can derez it immediately.
export function bypass(g: Game, p: Piece, cost?: L.Message) {
  const r = g.run!
  r.flags.bypass = 1
  const ice = publicCard(r.ice) ? L.text('Bypassed {card}', { card: L.card(r.ice.card.title) }) : L.msg('Bypassed ice')
  const via = publicCard(p) || (r.source === p && r.publicSource) ? L.card(p.card.title) : undefined
  g.report({ kind: 'run', side: 'runner', bypass: true }, L.line('runner', 'ice', ice, via, cost))
}

// Record the public source only once its replacement is committed. An
// optional offer (Cataloguer) and an off-run breach are separate actions.
export function replaceBreach(g: Game, p: Piece, target?: string, cost?: L.Message) {
  const r = g.run!
  r.flags.noBreach = 1
  const source = r.source === p && r.publicSource
    ? r.publicSource : publicCard(p) ? Object.freeze({ id: p.id, uid: p.uid }) : undefined
  if (!source) return
  r.replacement = Object.freeze({ server: r.server, source, ...(target && { target }) })
  const name = (id: string) => {
    const site = g.servers.find(s => s.id === id)
    return site ? L.server(site) : L.msg('the server')
  }
  const effect = target ? L.text('Breach {server} instead of {server2}', { server: name(target), server2: name(r.server) })
    : L.text('Replaces the breach of {server}', { server: name(r.server) })
  g.report({ kind: 'run', side: 'runner', replacement: r.replacement }, L.source(p.card.title, effect, cost))
}

// Only account for public costs. makeRun still offers each payment.
function affordableSites(
  g: Game, filter: Filter, clicks = 0, credits = 0, available?: number, blanksIdentities = false,
) {
  const corp = g.activeCards('corp')
  const sources = blanksIdentities ? corp.filter(p => p !== g.corp.identity) : corp
  return g.servers.filter(site => {
    if (!filter(site, g)) return false
    const cost = runCosts(g, site.id, sources)
    if (cost.clicks > g.runner.clicks - clicks) return false
    return !cost.fee || cost.fee <= (available ??= g.money('runner') - credits)
  })
}

function routes(filter: Filter, refund = 0, budget?: number): Effect['runTargets'] {
  return (g, clicks, credits, blanksIdentities) =>
    affordableSites(g, filter, clicks - refund, credits, budget, blanksIdentities).map(site => site.id)
}

type RunChoice = {
  prompt?: Message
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
  yield* runFromSites(g, p, sites, choice)
}

function* runFromSites(g: Game, p: Piece, sites: Site[], choice: RunChoice = {}): Flow {
  if (!sites.length) return
  const i = yield* g.choose(
    'runner', choice.prompt ?? msg('Choose a server'),
    sites.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), p, 'run',
  )
  if (choice.hosted) g.store(p, choice.hosted)
  const flags = choice.eligible ? Object.fromEntries(sites.map(s => ['eligible:' + s.id, 1])) : undefined
  yield* g.makeRun(sites[i].id, p, flags ? { flags } : undefined)
}

// At run end bad publicity credits have expired. Aircheck can still pay
// the next run's toll, but Trick Shot's credits are only live during runs.
const remoteTargets = (g: Game) => affordableSites(g, site => !central(site.id))
export const secondRemoteRun = orderAs(
  g => remoteTargets(g).length ? undefined : 'unavailable',
  function* (g, p) {
    const sites = remoteTargets(g)
    if (!sites.length) return
    const question = msg('Run a remote server? {0} has {1}₡ left.', cardName(p.card.title), p.counters.credit ?? 0)
    if (!(yield* g.yes('runner', {
      prompt: g.flags.freezePool ? joinMessages([question, msg('Your credit pool stays locked.')], ' ') : question,
      yes: sites.length === 1 ? msg('Run {0}', serverName(sites[0].label)) : msg('Choose remote'),
      no: msg('Skip second run'),
    }, p))) return
    p.marks.again = 1
    yield* runFromSites(g, p, sites)
  },
)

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
  runOn(filter, { prompt: msg('Choose a server to run'), eligible: true, hosted })
