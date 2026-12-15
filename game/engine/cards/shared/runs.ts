import type { BoardDetail } from '../../../types.ts'
import type { CardContext, RunEventCost } from '../../api.ts'
import { reply, ask, resolved, type cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName, type Message } from '../../messages.ts'
import { orderAs, type Effect, type Flow, type Game, type Piece, type Site } from '../../api.ts'
import { runFunds } from '../../payments.ts'
import { def } from '../../pieces.ts'
import { publicCard } from '../../projection.ts'
import { runCosts, runShortfall } from '../../run.ts'
import { clickAmount, combinedCost } from '../../actionTerms.ts'
import { central } from '../../state.ts'
import { firstRunEvent } from '../../turnLimits.ts'

// An access bonus can be limited or replaced before the breach.
export function grantAccess(g: Game, n = 1) {
  if (!n) return
  g.run!.extra += n
  g.log(L.run(L.extraAccess(n), ...g.attribution()))
}

type Filter = (site: Site, g: Game) => boolean
const any = () => true

// Commit the caption together with the bypass, while the encountered ice
// is still public. Reactions (e.g. Capybara) can derez it immediately.
export function bypass(g: Game, p: Piece, cost?: L.Message, detail?: BoardDetail) {
  const r = g.run!
  r.flags.bypass = 1
  const ice = publicCard(r.ice) ? L.text('Bypassed {card}', { card: L.card(r.ice) }) : L.msg('Bypassed ice')
  const via = publicCard(p) || (r.source === p && r.publicSource) ? L.card(p) : undefined
  return g.report({ kind: 'run', side: 'runner', bypass: true }, L.line('runner', 'ice', ice, via, cost), undefined, detail)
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
  g.report({ kind: 'run', side: 'runner', replacement: r.replacement }, L.source(p, effect, cost))
}

// Only account for public costs. makeRun still offers each payment.
function quoteSites(
  g: Game, filter: Filter, clicks = 0, play?: RunEventCost, available?: number,
) {
  const corp = g.activeCards('corp')
  const sources = play?.blanksIdentities ? corp.filter(p => p !== g.corp.identity) : corp
  const eligible = g.servers.filter(site => filter(site, g))
  const remainingClicks = g.runner.clicks - clicks
  const funds = () => available ??= runFunds(g, play)
  const missing: Message[] = []
  let restriction: Message | undefined
  const sites = eligible.filter(site => {
    const short = runShortfall(runCosts(g, site.id, sources), remainingClicks, funds)
    if (!short) return true
    if (short.restriction) restriction = short.restriction
    else missing.push(msg('You’ll be {0} short to run {1}.', amount(short.clicks, short.credits), serverName(site.label)))
    return false
  })
  if (restriction) missing.push(restriction)
  return { sites, missing }
}

function amount(clicks: number, credits = 0) {
  const money = msg('{0}₡', credits)
  if (!clicks) return money
  return credits ? combinedCost(clickAmount(clicks), money) : clickAmount(clicks)
}

function routes(filter: Filter, choice: RunChoice): Effect['runQuote'] {
  return (g, clicks, play) => {
    const playRefund = firstRunEvent(play?.event.card, (g.flags.playedRunEvent || 0) + 1)
      ? g.activeCards('runner').reduce((n, p) => n + (def(p).firstRunEventRefund ?? 0), 0) : 0
    const refund = (choice.refund ?? 0) + playRefund
    const { sites, missing } = quoteSites(g, filter, clicks - refund, play, choice.budget)
    const runTargets = sites.map(site => site.id)
    if (sites.length) return { runTargets }
    if (!missing.length) missing.push(choice.empty ?? msg('No affordable server for this run'))
    const spend = amount(clicks, play?.cost)
    const paid = refund ? msg('You’ll spend {0} and regain {1}.', spend, clickAmount(refund))
      : msg('You’ll still spend {0}.', spend)
    if (choice.oncePerTurn) missing.push(joinMessages([paid, msg('You can’t use this ability again this turn.')], ' '))
    else missing.push(paid)
    return { runTargets, playWarningMessage: joinMessages(missing, '\n') }
  }
}

type RunChoice = {
  prompt?: Message
  empty?: Message
  oncePerTurn?: boolean
  before?: (g: Game, p: Piece) => undefined
  refund?: number
  budget?: number
  // Gateway events track eligible servers across redirects, and may
  // host credits as soon as the player names the server.
  eligible?: boolean
  hosted?: number
  runEnd?: ReturnType<typeof cardRule<CardContext, void>>
}

type RunSource = CardContext

function prepareRun(g: Game, p: Piece, choice: RunChoice) {
  if (choice.oncePerTurn) p.marks.used = g.serial
  choice.before?.(g, p)
  if (choice.refund) g.changeClicks('runner', choice.refund, p)
}

// Register the card's route and consequences once. A paused run only needs
// its source. In particular, opening the server menu never repeats a refund.
function chooseRun(id: string, targets: (g: Game) => Site[], choice: RunChoice = {}): Effect {
  const launch = reply(function* (data: RunSource, i: number): Flow {
    const { g, p } = data
    const sites = targets(g)
    if (choice.hosted) g.store(p, choice.hosted, 'run')
    const flags = choice.eligible ? Object.fromEntries(sites.map(s => ['eligible:' + s.id, 1])) : undefined
    const run = g.makeRun(sites[i].id, p, flags ? { flags } : undefined)
    if (choice.runEnd) return yield* choice.runEnd.resolve(data, run)
    return yield* run
  })
  const route = id === 'second-remote' || id === 'any-server' ? { route: id } : { card: id }
  const destination = ask({ choose: 'run-server', ...route }, ({ g, p }: RunSource) =>
    g.choose('runner', choice.prompt ?? msg('Choose a server'),
      targets(g).map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), p, 'run'), launch)
  return function* (g, p) {
    prepareRun(g, p, choice)
    if (targets(g).length) return yield* destination({ g, p })
    if (choice.runEnd) return yield* choice.runEnd.resolve({ g, p }, resolved())
  }
}

// At run end bad publicity credits have expired. Aircheck can still pay
// the next run's toll, but Trick Shot's credits are only live during runs.
const remoteTargets = (g: Game) => quoteSites(g, site => !central(site.id)).sites
const anotherRemote = chooseRun('second-remote', remoteTargets)
const offerRemote = ask({ choose: 'second-remote-run' }, ({ g, p }: RunSource) => {
  const sites = remoteTargets(g)
  const question = msg('Run a remote server? {0} has {1}₡ left.', cardName(p), p.counters.credit ?? 0)
  return g.yes('runner', {
    prompt: g.flags.freezePool ? joinMessages([question, msg('Your credit pool stays locked.')], ' ') : question,
    yes: sites.length === 1 ? msg('Run {0}', serverName(sites[0].label)) : msg('Choose remote'),
    no: msg('Skip second run'),
  }, p)
},
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    p.marks.again = 1
    return yield* anotherRemote(g, p)
  })
export const secondRemoteRun = orderAs(
  g => remoteTargets(g).length ? undefined : 'unavailable',
  function* (g, p) {
    if (remoteTargets(g).length) return yield* offerRemote({ g, p })
  },
)

// Opt in when the first server can be chosen from public information.
// If playing a card reveals information first, use run() in its effect.
export function runOn(id: string, filter: Filter = any, choice: RunChoice = {}): Effect {
  const effect = chooseRun(id, g => g.servers.filter(s => filter(s, g)), choice)
  effect.runQuote = routes(filter, choice)
  return effect
}

export const freeRun = runOn('any-server')
export const run = freeRun

export function runAt(id: string, choice: Pick<RunChoice, 'before' | 'oncePerTurn'> = {}, flags?: Record<string, number>): Effect {
  const effect: Effect = function* (g, p) {
    prepareRun(g, p, choice)
    return yield* g.makeRun(id, p, flags ? { flags: { ...flags } } : undefined)
  }
  effect.runQuote = routes(s => s.id === id, choice)
  return effect
}

export const runEvent = (id: string, filter?: Filter, hosted = 0) =>
  runOn(id, filter, { prompt: msg('Choose a server to run'), eligible: true, hosted })
