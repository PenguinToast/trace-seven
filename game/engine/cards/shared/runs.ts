import { after, follow, resolved } from '../../effects.ts'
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
  before?: (g: Game, p: Piece) => undefined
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
  return yield* runFromSites(g, p, sites, choice)
}

function* runFromSites(g: Game, p: Piece, sites: Site[], choice: RunChoice = {}): Flow {
  if (!sites.length) return
  return yield* follow(g.choose(
    'runner', choice.prompt ?? msg('Choose a server'),
    sites.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), p, 'run',
  ), sharedRunFromSitesResolveAfterChoose, { g, p, sites, hosted: choice.hosted, eligible: choice.eligible })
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
    return yield* follow(g.yes('runner', {
      prompt: g.flags.freezePool ? joinMessages([question, msg('Your credit pool stays locked.')], ' ') : question,
      yes: sites.length === 1 ? msg('Run {0}', serverName(sites[0].label)) : msg('Choose remote'),
      no: msg('Skip second run'),
    }, p), sharedSecondRemoteRunResolveAfterYes, { g, p, sites })
  },
)

// Opt in when the first server can be chosen from public information.
// If playing a card reveals information first, use run() in its effect.
export function runOn(filter: Filter = any, choice: RunChoice = {}): Effect {
  const effect: Effect = function* (g, p) {
    choice.before?.(g, p)
    const attempt = run(g, p, filter, choice)
    if (!choice.after) return yield* attempt
    return yield* follow(attempt, afterRun, { g, p, consequence: choice.after })
  }
  effect.runTargets = routes(filter, choice.refund, choice.budget)
  return Object.assign(effect, { afterRun: choice.after })
}

export const freeRun = runOn()

export function runAt(id: string, before?: Effect, flags?: Record<string, number>): Effect {
  const effect: Effect = function* (g, p) {
    return yield* follow(before ? before(g, p) : resolved(), runAtEffectAfterBefore, { g, p, id, flags })
  }
  effect.runTargets = routes(s => s.id === id)
  return effect
}

export const runEvent = (filter?: Filter, hosted = 0) =>
  runOn(filter, { prompt: msg('Choose a server to run'), eligible: true, hosted })

const sharedRunFromSitesResolveAfterChoose = after('shared-runFromSites', 'resolve-after-choose',
  function* ({ g, p, hosted, eligible, sites }: { g: Game; p: Piece; hosted?: number; eligible?: boolean; sites: Site[] }, i: number): Flow {
    if (hosted) g.store(p, hosted)
    const flags = eligible ? Object.fromEntries(sites.map(s => ['eligible:' + s.id, 1])) : undefined
    yield* g.makeRun(sites[i].id, p, flags ? { flags } : undefined)
  })

const sharedSecondRemoteRunResolveAfterYes = after('shared-secondRemoteRun', 'resolve-after-yes',
  function* ({ g, p, sites }: { g: Game; p: Piece; sites: Site[] }, answer: boolean): Flow {
    if (!answer) return
    p.marks.again = 1
    yield* runFromSites(g, p, sites)
  })

const runAtEffectAfterBefore = after('runAt', 'effect-after-before',
  function* ({ g, p, id, flags }: { g: Game; p: Piece; id: string; flags: Record<string, number> | undefined }): Flow {
    yield* g.makeRun(id, p, flags ? { flags: { ...flags } } : undefined)
  })

const afterRun = after('runOn', 'afterRun',
  function* ({ g, p, consequence }: { g: Game; p: Piece; consequence: Effect }): Flow {
    return yield* consequence(g, p)
  })
