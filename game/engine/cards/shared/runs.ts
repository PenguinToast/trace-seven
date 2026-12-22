import type { BoardDetail } from '../../../types.ts'
import type { CardContext, Run, RunEventCost } from '../../api.ts'
import { reply, ask, offer, resolved, type cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, named, opaque, serverName, type Message } from '../../messages.ts'
import { orderAs, wrapEffect, type Effect, type Flow, type Game, type Piece, type Site } from '../../api.ts'
import { runFunds } from '../../payments.ts'
import { def, warn } from '../../pieces.ts'
import { publicCard } from '../../projection.ts'
import { runCostExplanation, runCosts, runShortfall, runSources, type RunCharge } from '../../run.ts'
import { namedReason } from '../../requirements.ts'
import { additionalCost, clickAmount, paymentAmount } from '../../actionTerms.ts'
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
  if (r.ice && (def(r.ice).noBypass || g.mod('noBypass', r.ice)))
    return g.report({ kind: 'run', side: 'runner' }, L.source(r.ice, msg('Cannot bypass this ice.')))
  r.flags.bypass = 1
  const ice = publicCard(r.ice) ? L.text('Bypassed {card}', { card: L.card(r.ice) }) : L.msg('Bypassed ice')
  const via = publicCard(p) || (r.source === p && r.publicSource) ? L.card(p) : undefined
  return g.report({ kind: 'run', side: 'runner', bypass: true }, L.line('runner', 'ice', ice, via, cost), undefined, detail)
}

export const corpLossPreview = (g: Game, n: number) =>
  named('Corp loses {credits}', { credits: opaque(Math.min(g.corp.credits, n) + '₡') })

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
  g: Game, eligible: Site[], clicks = 0, play?: RunEventCost, available?: number,
) {
  const corp = g.activeCards('corp')
  const sources = play?.blanksIdentities ? corp.filter(p => p !== g.corp.identity) : corp
  const remainingClicks = g.runner.clicks - clicks
  const funds = () => available ??= runFunds(g, play)
  const warnings = new Map<string, Message>()
  const prohibited = new Map<string, Message>()
  let tolls: Map<string, RunCharge[]> | undefined
  const sites = eligible.filter(site => {
    const cost = runCosts(g, site.id, sources)
    const short = runShortfall(cost, remainingClicks, funds)
    if (!short) {
      if (cost.charges) (tolls ??= new Map()).set(site.id, cost.charges)
      return true
    }
    const reason = short.restriction ?? msg('You’ll be {0} short to run {1}.', paymentAmount(short.clicks, short.credits), serverName(site.label))
    const reasons = short.restriction ? prohibited : warnings
    reasons.set(site.id, namedReason(reason, runSources(g, cost, short)))
    return false
  })
  return { sites, warnings, prohibited, tolls }
}

function routes(filter: Filter, choice: RunChoice): Effect['runQuote'] {
  return (g, clicks, play) => {
    const playRefund = firstRunEvent(play?.event.card, (g.flags.playedRunEvent || 0) + 1)
      ? g.activeCards('runner').reduce((n, p) => n + (def(p).firstRunEventRefund ?? 0), 0) : 0
    const refund = (choice.refund ?? 0) + playRefund
    const eligible = g.servers.filter(site => filter(site, g))
    const { sites, warnings, prohibited } = quoteSites(g, eligible, clicks - refund, play, choice.budget)
    if (sites.length) return choice.additionalCost ? undefined : { runTargets: sites.map(site => site.id) }
    const missing = [...warnings.values()]
    if (prohibited.size) missing.push(prohibited.values().next().value!)
    if (!missing.length) missing.push(choice.empty ?? msg('No affordable server for this run'))
    const spend = paymentAmount(clicks, play?.cost)
    const paid = refund ? msg('You’ll spend {0} and regain {1}.', spend, clickAmount(refund))
      : msg('You’ll still spend {0}.', spend)
    if (choice.oncePerTurn) missing.push(joinMessages([paid, msg('You can’t use this ability again this turn.')], ' '))
    else missing.push(paid)
    if (choice.additionalCost) missing.push(additionalCost(choice.additionalCost))
    return { runTargets: [], playWarningMessage: joinMessages(missing, '\n') }
  }
}

type RunChoice = {
  prompt?: Message
  // A dangerous additional cost requires deliberate activation. Report
  // it in warnings and leave server-drop shortcuts off.
  additionalCost?: Message
  empty?: Message
  oncePerTurn?: boolean
  before?: (g: Game, p: Piece) => undefined
  refund?: number
  budget?: number
  // Gateway events track eligible servers across redirects, and may
  // host credits as soon as the player names the server.
  eligible?: boolean
  iceRezzesRemaining?: number
  hosted?: number
  runEnd?: ReturnType<typeof cardRule<CardContext, void>>
}

// The card owns its payment and any continuation it opens before the run.
export function deliberateRun(
  filter: Filter, choice: { additionalCost: Message; oncePerTurn?: boolean }, effect: Effect,
): Effect {
  const run = wrapEffect(effect, (g, p, t) => {
    prepareRun(g, p, choice)
    return effect(g, p, t)
  })
  run.runQuote = routes(filter, choice)
  return run
}

type RunSource = CardContext

function prepareRun(g: Game, p: Piece, choice: RunChoice) {
  if (choice.oncePerTurn) p.marks.used = g.serial
  choice.before?.(g, p)
  if (choice.refund) g.changeClicks('runner', choice.refund, p)
}

// Quote again after paying the activation costs. Prohibitions have no
// executable key. A toll can still be declined, so keep its server selectable.
export function chooseRunServer(g: Game, eligible: Site[], question: Message, focus?: Piece) {
  const { warnings, prohibited, tolls } = quoteSites(g, eligible)
  const allowed = eligible.filter(site => !prohibited.has(site.id))
  const pick = allowed.length
    ? g.choose('runner', question, allowed.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), focus, 'run')
    : g.choose('runner', prohibited.values().next().value ?? msg('No affordable server for this run'),
      [{ value: 'skip', ...labeled(msg('Continue without running')) }], focus)
  return offer<Site | undefined>(() => {
    const decision = pick.open()
    if (prohibited.size) decision.prohibitedRuns = Object.fromEntries(prohibited)
    for (const option of decision.options) {
      const id = String(option.mode)
      const warning = warnings.get(id)
      if (warning) warn(option, warning)
      const toll = tolls?.get(id)
      if (toll) option.costExplanation = runCostExplanation(g, toll)
    }
    return decision
  }, (i, decision) => allowed[pick.take(i, decision)], () => {
    const single = pick.begin?.()
    if (single) return { value: allowed[single.value] }
  })
}

// Register the card's route and consequences once. A paused run only needs
// its source. In particular, opening the server menu never repeats a refund.
function chooseRun(id: string, targets: (g: Game) => Site[], choice: RunChoice = {}): Effect {
  const launch = reply(function* (data: RunSource, site: Site | undefined): Flow {
    const { g, p } = data
    if (site && choice.hosted) g.store(p, choice.hosted, 'run')
    // Redirects can reach sites prohibited at initiation.
    const props: Partial<Run> = {}
    if (choice.eligible) props.flags = Object.fromEntries(targets(g).map(t => ['eligible:' + t.id, 1]))
    if (choice.iceRezzesRemaining !== undefined) props.iceRezzesRemaining = choice.iceRezzesRemaining
    const run = site ? g.makeRun(site.id, p, props) : resolved()
    if (choice.runEnd) return yield* choice.runEnd.resolve(data, run)
    return yield* run
  })
  const route = id === 'second-remote' || id === 'any-server' ? { route: id } : { card: id }
  const destination = ask({ choose: 'run-server', ...route }, ({ g, p }: RunSource) =>
    chooseRunServer(g, targets(g), choice.prompt ?? msg('Choose a server'), p), launch)
  return function* (g, p) {
    prepareRun(g, p, choice)
    if (targets(g).length) return yield* destination({ g, p })
    if (choice.runEnd) return yield* choice.runEnd.resolve({ g, p }, resolved())
  }
}

// At run end bad publicity credits have expired. Aircheck can still pay
// the next run's toll, but Trick Shot's credits are only live during runs.
const remoteTargets = (g: Game) => quoteSites(g, g.servers.filter(site => !central(site.id))).sites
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
  if (filter === any && !choice.additionalCost && !choice.oncePerTurn) effect.runDestination = 'any'
  return effect
}

export const freeRun = runOn('any-server')
export const run = freeRun

export function runAt(id: string, choice: Pick<RunChoice, 'before' | 'oncePerTurn' | 'additionalCost'> = {}, flags?: Record<string, number>): Effect {
  const effect: Effect = function* (g, p) {
    prepareRun(g, p, choice)
    return yield* g.makeRun(id, p, flags ? { flags: { ...flags } } : undefined)
  }
  effect.runQuote = routes(s => s.id === id, choice)
  if (!choice.additionalCost && !choice.oncePerTurn && (id === 'rd' || id === 'hq' || id === 'archives'))
    effect.runDestination = id
  return effect
}

export const runEvent = (id: string, filter?: Filter, hosted = 0) =>
  runOn(id, filter, { prompt: msg('Choose a server to run'), eligible: true, hosted })
