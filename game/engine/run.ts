import { cardOrigin, ruleOrigin, type ActionOrigin } from './logOrigin.ts'
import { clearIceIntent, clearIntent, commitIntent } from './earlyChoice.ts'
import type { EventRef } from './transcript.ts'
import { reply, ask, domainQuestion, mechanic } from './effects.ts'
import { creditMessage, labeled, msg, serverName, type Message } from './messages.ts'
import * as L from './logMessages.ts'
import type { Flow, Game, Piece, Run, Site } from './api.ts'
import type { Match } from './match.ts'
import type { IceOffer } from './priority.ts'
import type { CardAction, ModifierPart, RunOutcome } from '../types.ts'
import { addedCost } from './priceDetails.ts'
import { action, def, printed } from './pieces.ts'
import { publicCard, runTraversal } from './projection.ts'
import { bag, central, createRun } from './state.ts'

// The granting card can move or start another run. Keep its public
// identity at launch and link outcomes to this particular start.
export function runOrigin(r: Run): ActionOrigin | undefined {
  return r.publicSource
    ? { ...cardOrigin(r.publicSource, undefined, r.publicSource.uid), play: r.playEntry, action: r.action }
    : r.startEntry && { entry: r.startEntry }
}

function runOutcomeOrigin(r: Run) {
  return r.startEntry ? { entry: r.startEntry, action: r.action } : runOrigin(r) ?? ruleOrigin('run')
}

// Redirecting just before approach skips the new server's ice. Restarting
// outside its ice changes traversal, but a forced encounter must finish first.
export function redirectRun(g: Game, server: string, position: 'inside' | 'outside') {
  const r = g.run!
  const site = g.servers.find(s => s.id === server)!
  const from = r.server, fromIceAhead = runTraversal(g, r).iceAhead
  r.server = server
  if (position === 'outside') {
    r.flags[r.flags.forcedDepth ? 'redirectAfterEncounter' : 'redirected'] = 1
    r.position = site.ice.length
  }
  const redirect = Object.freeze({ from, fromIceAhead, server, iceAhead: runTraversal(g, r).iceAhead })
  const destination = L.server(site)
  const move = from === server && position === 'outside'
    ? L.outermostPosition(destination) : L.text('Run redirected to {server}', { server: destination })
  g.report({ kind: 'run', side: 'runner', redirect }, L.run(move, ...g.attribution()))
}

// Preserve the actual stopping point before a forced encounter unwinds
// or a run-end ability moves the ice. Success has already been reported
// if an effect ends a successful run before the breach.
export function reportRunStop(g: Match, r: Run, cause?: Piece | 'jack', fired?: EventRef, action?: CardAction) {
  if (r.flags.offRun || r.successful || r.flags.reportedStop) return
  const source = cause !== 'jack' && publicCard(cause) ? cause : undefined
  const kind = cause === 'jack' ? 'jack' : source?.card.type === 'ice' ? 'ice' : 'stop'
  const outcome: RunOutcome = Object.freeze({
    kind, server: r.server, iceAhead: runTraversal(g, r).iceAhead,
    ...(source && { sourceUid: source.uid, sourceId: source.id }),
  })
  let text = L.run(L.msg('Run ends'))
  if (kind === 'jack') {
    const site = g.servers.find(s => s.id === r.server)
    text = L.run(site ? L.text('Runner jacks out of {server}', { server: L.server(site) }) : L.msg('Runner jacks out'))
  } else if (source) text = L.line(source.owner, 'run', L.text('{card} ends the run', { card: L.card(source) }))
  const origin = source && fired ? { entry: fired, action }
    : cause === 'jack' ? ruleOrigin('jack-out')
    : source && action ? { ...cardOrigin(source, undefined, source.uid), action }
    : cause ? g.resources.originOf(cause) : runOutcomeOrigin(r)
  const entry = g.transcript.append(text, undefined, { kind: 'run', side: 'runner', outcome }, origin)
  ending(g, r, entry)
  r.flags.reportedStop = 1
}

function runRefused(unaffordable: boolean, site: Site, cost: number, clicks: number, sources: L.Message[]) {
  const server = L.server(site)
  if (cost && clicks) return L.runner(L.text(unaffordable ? 'Runner can’t pay {credits} and {clicks} to run {server}'
    : 'Runner declines to pay {credits} and {clicks} to run {server}', { credits: L.credits(cost), clicks: L.clicks(clicks), server }), ...sources)
  return L.runner(cost ? L.text(unaffordable ? 'Runner can’t pay {credits} to run {server}' : 'Runner declines to pay {credits} to run {server}',
    { credits: L.credits(cost), server }) : L.text(unaffordable ? 'Runner can’t pay {clicks} to run {server}'
    : 'Runner declines to pay {clicks} to run {server}', { clicks: L.clicks(clicks), server }), ...sources)
}

type RunFees = { credits: Piece[]; clicks: Piece[] }
export type RunCharge = { source: Piece; credits: number; clicks: number }

type RunPrice = {
  fee: number
  clicks: number
  charges?: RunCharge[]
  agenda?: Piece
  restriction?: Message
  blocker?: Piece
}

// Menu quotes reuse the active cards across servers. Execution always
// recalculates both costs after the event or ability has been paid for.
export function runCosts(g: Game, server: string, sources = g.activeCards('corp'), basic = false): RunPrice {
  if (g.flags["noRun:" + server]) return { fee: Infinity, clicks: 0, restriction: msg("Cannot run this server again this turn.") }
  if (g.flags.noMoreRuns) return { fee: Infinity, clicks: 0, restriction: msg('No more runs this turn.') }
  let total = 0, clicks = 0
  let charges: RunCharge[] | undefined
  let agenda: Piece | undefined
  for (const p of sources) {
    const rule = def(p)
    const restriction = rule.runRestriction?.(g, p, server)
    // Exclude prohibited sites from affordability checks. When an event
    // names one anyway, only the restriction belongs in its prompt and log.
    if (restriction) return { fee: Infinity, clicks, restriction, blocker: p }
    if (rule.agendaToll?.(g, p, server)) agenda = p
    const cost = rule.runCost?.(g, p, server) ?? 0
    const toll = (rule.runClicks?.(g, p, server) ?? 0) + (basic ? rule.mod?.basicRunClicks?.(g, p) ?? 0 : 0)
    if (!cost && !toll) continue
    charges ??= []
    charges.push({ source: p, credits: cost, clicks: toll })
    total += cost
    clicks += toll
  }
  return { fee: Math.max(0, total), clicks, charges, ...(agenda && { agenda }) }
}

// Pending payments retain their existing resource-specific source lists.
function runFees(charges: RunCharge[]): RunFees {
  const fees: RunFees = { credits: [], clicks: [] }
  for (const { source, credits, clicks } of charges) {
    if (credits) fees.credits.push(source)
    if (clicks) fees.clicks.push(source)
  }
  return fees
}

export function runCostExplanation(g: Game, charges: RunCharge[]) {
  const money: ModifierPart[] = [], time: ModifierPart[] = []
  for (const charge of charges) {
    const label = g.attribution(undefined, charge.source)[0] ?? msg('Card ability')
    if (charge.credits) money.push({ label, amount: charge.credits })
    if (charge.clicks) time.push({ label, amount: charge.clicks })
  }
  return addedCost(money, time)
}

// Use the payment log's public prints and deduplication. A shortfall
// names only contributors to the resource(s) the Runner lacks.
function runChargeSources(price: ReturnType<typeof runCosts> | Toll,
  short?: { clicks: number; credits: number }) {
  if ('blocker' in price && price.blocker) return [price.blocker]
  const fees = 'fees' in price ? price.fees : price.charges && runFees(price.charges)
  if (!fees) return []
  return [...new Set([
    ...(!short || short.credits ? fees.credits : []),
    ...(!short || short.clicks ? fees.clicks : []),
  ])]
}

export function runSources(g: Game, price: ReturnType<typeof runCosts> | Toll,
  short?: { clicks: number; credits: number }) {
  return g.attribution(undefined, runChargeSources(price, short))
}

// Only look up funding sources when a toll actually requires credits.
export function runShortfall(cost: ReturnType<typeof runCosts>, clicks: number, credits: () => number) {
  if (cost.restriction) return { restriction: cost.restriction, clicks: 0, credits: 0 }
  const time = Math.max(0, cost.clicks - clicks)
  const money = cost.fee ? Math.max(0, cost.fee - credits()) : 0
  if (time || money) return { clicks: time, credits: money }
}

export function canPayRun(cost: ReturnType<typeof runCosts>, clicks: number, credits: () => number) {
  return !runShortfall(cost, clicks, credits)
}

type RunAttempt = { g: Match; site: Site; source?: Piece; props?: Partial<Run> }
type Toll = RunAttempt & { cost: number; clicks: number; fees: RunFees }

export function* makeRun(g: Match, server: string, source?: Piece, props?: Partial<Run>): Flow {
  const site = g.servers.find(s => s.id === server)
  if (!site) return
  const attempt = { g, site, source, props }
  if (props?.flags?.freeRun) return yield* beginRun(attempt)
  const price = runCosts(g, server, undefined, !source)
  const { fee: cost, clicks, restriction } = price
  if (!restriction && !cost && !clicks && !price.agenda) return yield* beginRun(attempt)
  if (!canPayRun(price, g.runner.clicks, () => g.money('runner', 'run'))) {
    if (!source) return
    const charges = runChargeSources(price)
    const sources = g.attribution(undefined, charges)
    g.logSelection('runner', restriction ? L.run(L.server(site), restriction, ...sources) : runRefused(true, site, cost, clicks, sources), charges)
    return yield* denyRun({ g, site, source, cost, clicks, restricted: !!restriction })
  }
  const toll = { ...attempt, cost, clicks, fees: runFees(price.charges ?? []) }
  if (!source) return yield* payToll(toll)
  return yield* offerToll(toll)
}

function runPrice(cost: number, clicks: number) {
  const time = clicks === 1 ? msg('{0} click', clicks) : msg('{0} clicks', clicks)
  return !cost ? time : !clicks ? creditMessage(cost) : msg('{0} and {1}', creditMessage(cost), time)
}

const runDenied = reply(function* ({ g, source }: Denied): Flow {
  def(source).refusedRun?.(g, source)
})
const confirmToll = reply(function* (toll: Toll, accepted: boolean): Flow {
  if (accepted) return yield* payToll(toll)
  const { g, site, cost, clicks } = toll
  const charges = runChargeSources(toll)
  g.logSelection('runner', runRefused(false, site, cost, clicks, g.attribution(undefined, charges)), charges)
  if (toll.source) def(toll.source).refusedRun?.(g, toll.source)
})

const offerToll = ask({ choose: 'pay-run-toll' }, (toll: Toll) => {
  const { g, site, source, cost, clicks } = toll
  const prompt = cost || clicks
    ? msg('Pay {0} to run {1}?', runPrice(cost, clicks), serverName(site.label))
    : msg('Run {0}', serverName(site.label))
  const agenda = runCosts(g, site.id).agenda
  const extra = agenda ? [msg('Trash an agenda from your score area'), ...g.attribution(undefined, agenda)] : []
  return g.yes('runner', L.join([prompt, ...runSources(g, toll), ...extra]), source)
}, confirmToll)

const unaffordableRun = (site: Site, cost: number, clicks: number) =>
  msg('You can’t pay {0} to run {1}.', runPrice(cost, clicks), serverName(site.label))

type Denied = { g: Match; site: Site; source: Piece; cost: number; clicks: number; restricted: boolean }
const denyRun = ask({ choose: 'acknowledge-run-cost' }, ({ g, site, source, cost, clicks, restricted }: Denied) => {
  const price = runCosts(g, site.id)
  const reason = restricted ? price.restriction! : unaffordableRun(site, cost, clicks)
  const prompt = L.join([reason, ...runSources(g, price)])
  return g.choose('runner', prompt, [{ value: 'skip', ...labeled(msg('Continue without running')) }], source)
}, runDenied)

type ClickToll = RunAttempt & { clicks: number; clickFees: Piece[] }

function* payToll({ cost, fees, ...attempt }: Toll): Flow {
  const remaining = { ...attempt, clickFees: fees.clicks }
  if (!cost) return yield* spendRunClicks(remaining)
  return yield* runTiming.resolve(remaining, attempt.g.payFee(cost, fees.credits, 'run'))
}

function* spendRunClicks({ clicks, clickFees, ...attempt }: ClickToll): Flow {
  if (clicks) attempt.g.spendClicks('runner', clicks, clickFees)
  return yield* payAgendaToll(attempt)
}

function* payAgendaToll(attempt: RunAttempt): Flow {
  const { g, site } = attempt
  const p = runCosts(g, site.id).agenda
  if (p) return yield* agendaToll({ ...attempt, p })
  return yield* beginRun(attempt)
}
const agendaToll = ask({ choose: 'run-agenda-toll' },
  ({ g, p }: RunAttempt & { p: Piece }) => g.pick('runner', msg('Trash an agenda from your score area'), g.runner.scored, false, p),
  function*({ p: _, ...attempt }, t): Flow {
    if (t) return yield* runTiming.resolve({ ...attempt, agendaCost: true }, attempt.g.trashMany([t], 'runner'))
  })

type Running = { g: Match; previousRun?: Run }
type Starting = Running & { site: Site }

function* beginRun({ g, site, source, props }: RunAttempt): Flow {
  const server = site.id
  if (!source && g.deckIncludes('corp', d => !!d.tracksBasicRun)) g.flags.basicRun = 1
  const r = createRun(server, { source, position: site.ice.length, ...props })
  const previousRun = g.run
  g.run = r
  const badPub = g.corp.badPub + g.mod('extraBadPub')
  r.credits += badPub
  const publicSource = publicCard(source)
  if (publicSource) {
    r.publicSource = Object.freeze({ uid: source.uid, id: source.id })
    if (source.marks.resolving) r.playEntry = source.playEntry
    const action = source.marks.resolving ? source.playAction : g.effectAction
    if (action?.id === source.id && action.uid === source.uid) r.action = action
  }
  const start = Object.freeze({
    server,
    ...(badPub && { badPub: badPub }),
    ...(publicSource && { sourceUid: source.uid, sourceId: source.id }),
  })
  const via = publicSource && L.card(source)
  const entry = g.report({ kind: 'run', side: 'runner', start }, L.run(L.text('Runner runs {server}', { server: L.server(site) }), via),
    undefined, undefined, runOrigin(r) ?? (source && g.resources.cardOrigin(source)))
  r.startEntry = entry
  g.resources.started(r, entry)
  if (badPub) g.resources.record(entry, 'runner', 'runCredits', badPub, 'Bad publicity')
  g.flags.runs = (g.flags.runs || 0) + 1
  g.flags['ran:' + server] = (g.flags['ran:' + server] || 0) + 1
  g.heistEffects?.runStart(g)
  return yield* runTiming.resolve({ g, previousRun, site, event: 'runStart' }, g.emit('runStart', source))
}

function ending(g: Match, r: Run, entry: EventRef) {
  if (r.source) {
    g.resources.anchor(r.source, 'expire', entry)
    g.transcript.resolving(entry, r.source)
  }
  g.resources.endRun(r, entry)
}

export function* finishRun({ g, previousRun }: Running): Flow {
  const r = g.run!
  const run = { g, previousRun }
  clearIntent(g, 'approach-server')
  clearIceIntent(g)
  r.phase = 'run-end'
  for (const site of g.servers) for (const ice of site.ice)
    for (const type of ['barrier', 'sentry', 'code gate']) delete ice.marks['paint:' + type]
  r.flags.remainingCredits = r.credits
  if (!r.successful && r.ended) reportRunStop(g, r) // Also covers a vanished server.
  else {
    const entry = g.effect('runEnd', L.run(L.msg(r.successful ? 'Run ends · successful' : 'Run ends')), runOutcomeOrigin(r))
    ending(g, r, entry)
  }
  g.resources.expire(r)
  r.credits = 0
  // 6.9.6c precedes the end of the run. Reaching a server under
  // Crisium or losing the attacked server is neither success nor failure.
  if (!r.successful) {
    if (r.flags.reachedServer || !g.servers.some(site => site.id === r.server)) {
      g.flags.neutralRuns = (g.flags.neutralRuns || 0) + 1
    } else if (g.observes('unsuccessful', r.source)) {
      r.flags.declaringFailure = 1
      return yield* runTiming.resolve({ ...run, event: 'unsuccessful' }, g.emit('unsuccessful', r.source))
    }
  }
  return yield* afterRun(run)
}

function* afterRun(run: Running): Flow {
  const { g } = run
  if (g.heistEffects) return yield* runTiming.resolve({ ...run, heist: 'run-end' }, g.heistEffects.runEnd(g))
  return yield* endReactions(run)
}

function* endReactions({ g, previousRun }: Running): Flow {
  return yield* runTiming.resolve({ g, previousRun, event: 'runEnd' }, g.emit('runEnd', g.run!.source))
}

// The same movement window can lead inward, restart on another server
// or end the run. Keep the original site until any redirect is resolved.
type Path = Starting & { offer?: IceOffer }

// A run can be interrupted inside a priority window or while its event is
// being resolved. Those are different timing points even when the public
// run phase is the same. Redirects can also change the current run phase.
type RunProgress = ClickToll | (RunAttempt & { agendaCost: true })
  | (Path & { window: 'initiation' | 'approach-ice' | 'movement' | 'inward' | 'approach-server' })
  | (Path & { event: 'runStart' | 'approachIce' | 'passIce' | 'beforeApproach' | 'approachServer' | 'jackOut' })
  | (Running & { event: 'success' | 'replaceBreach' | 'unsuccessful' | 'runEnd' })
  | (Running & { heist: 'run-end' })

const runTiming = mechanic('run', function* (progress: RunProgress): Flow {
  if ('agendaCost' in progress) return yield* beginRun(progress)
  if ('clickFees' in progress) return yield* spendRunClicks(progress)
  const { g } = progress
  const r = g.run!
  if ('heist' in progress) return yield* endReactions(progress)
  if ('window' in progress) {
    const { window, ...path } = progress
    switch (window) {
      case 'initiation': return yield* approachNext(path)
      case 'approach-ice':
        if (r.flags.redirected) return yield* approachNext(path)
        if (r.ice!.rezzed && !r.ended) return yield* g.encounterIce(r.ice!, path.site, path.previousRun)
        return yield* passIce(path)
      case 'movement': {
        const choice = g.priorityIntent?.window === 'movement' ? g.priorityIntent : undefined
        if (choice?.state === 'open' || r.ended || r.flags.redirected) clearIntent(g, 'movement')
        if (r.ended) return yield* finishRun(path)
        if (r.flags.redirected) return yield* approachNext(path)
        // A choice made while passing priority takes effect only at 6.9.4c.
        if (choice?.state === 'queued') {
          commitIntent(g)
          return yield* onMovementChoice(path, { kind: choice.choice })
        }
        return yield* jackOut(path)
      }
      case 'inward':
      case 'approach-server':
        if (r.position || r.flags.redirected) return yield* approachNext(path)
        if (r.ended) return yield* finishRun(path)
        return yield* runTiming.resolve({ ...path, event: 'beforeApproach' }, g.emit('beforeApproach'))
    }
  }
  if ('site' in progress) {
    const { event, ...path } = progress
    switch (event) {
      case 'runStart':
        r.position = path.site.ice.length
        path.offer = {}
        return yield* runTiming.resolve({ ...path, window: 'initiation' }, g.window('initiation', path.offer))
      case 'approachIce':
        clearIceIntent(g)
        return yield* runTiming.resolve({ ...path, window: 'approach-ice' }, g.window('approach-ice', path.offer))
      case 'passIce': return yield* leaveIce(path)
      case 'jackOut': return yield* inward(path)
      case 'beforeApproach': {
        path.site = g.servers.find(s => s.id === r.server) ?? path.site
        if (r.position || r.flags.redirected) return yield* approachNext(path)
        if (r.ended) return yield* finishRun(path)
        const key = 'approach:' + r.server
        r.flags[key] = (r.flags[key] || 0) + 1
        return yield* runTiming.resolve({ ...path, event: 'approachServer' }, g.emit('approachServer'))
      }
      case 'approachServer':
        clearIntent(g, 'approach-server')
        if (r.flags.encounterInnermost) {
          delete r.flags.encounterInnermost
          const first = path.site.ice[0]
          if (!r.ended && !r.flags.redirected && first?.rezzed) {
            r.position = 1
            r.ice = first
            r.flags.approached = 1
            r.phase = 'approach-ice'
            return yield* g.encounterIce(first, path.site, path.previousRun)
          }
        }
        if (r.position || r.flags.redirected) return yield* approachNext(path)
        if (r.ended) return yield* finishRun(path)
        return yield* reachServer(path)
    }
  }
  const { event, ...run } = progress
  if (event === 'unsuccessful') {
    delete r.flags.declaringFailure
    return yield* afterRun(run)
  }
  if (event === 'runEnd') {
    g.run = run.previousRun
    return
  }
  if (r.ended || r.flags.noBreach) return yield* finishRun(run)
  if (event === 'success' && r.successful)
    return yield* runTiming.resolve({ ...run, event: 'replaceBreach' }, g.emit('replaceBreach', r.source))
  return yield* breachReachedServer(run)
}, (child, state) =>
  'agendaCost' in state ? child.trash :
  'clickFees' in state ? child.pays('runner', undefined, undefined, 'run') :
  'window' in state ? child.window(state.window) :
  'heist' in state ? !!child.game.heistEffects && child.draw :
  state.event === 'jackOut' ? child.mechanic === 'run-interrupt' : child.event === state.event)

function* approachNext(path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.ended) return yield* finishRun(path)
  clearIntent(g, 'approach-server')
  r.pastIce = undefined
  if (r.flags.redirected) {
    clearIceIntent(g)
    path.offer = {}
    r.ice = undefined
    r.flags.redirected = 0
  }
  if (path.site.id !== r.server) {
    const next = g.servers.find(s => s.id === r.server)
    if (!next) {
      r.ended = true
      return yield* finishRun(path)
    }
    path.site = next
  }
  const directEncounter = r.flags.redirectEncounter
  if (directEncounter) delete r.flags.redirectEncounter
  const ice = path.site.ice[r.position - 1]
  if (!ice) {
    clearIceIntent(g)
    r.position = 0
    if (!path.site.ice.length && g.observes('passAllIce')) {
      r.phase = 'movement'
      return yield* runTiming.resolve({ ...path, event: 'passIce' },
        g.triggers({ event: 'passIce', batch: [{ event: 'passAllIce' }] }))
    }
    return yield* movement(path)
  }
  r.ice = ice
  delete r.replacementIce
  r.flags.lastFullyBroken = 0
  r.flags.approached = 1
  r.phase = 'approach-ice'
  r.subs = []
  r.boosts = bag()
  r.flags.bypass = 0
  r.flags.noEtr = 0
  if (directEncounter) return yield* (ice.rezzed ? g.encounterIce(ice, path.site, path.previousRun) : passIce(path))
  if (path.offer?.declined && g.observes('approachIce', ice)) path.offer = {}
  return yield* runTiming.resolve({ ...path, event: 'approachIce' }, g.emit('approachIce', ice))
}

export function* passIce(path: Path): Flow {
  const { g, site } = path
  const r = g.run!
  let ice = r.ice!
  if (r.ended) return yield* finishRun(path)
  if (r.flags.redirected) return yield* approachNext(path)
  r.phase = 'movement'
  const bypassed = r.flags.bypass ? ice : undefined
  // CR 6.2.7c, 6.6.2: a swap to HQ ends the encounter with
  // the old ice, but the Runner passes the new ice in its position.
  if (r.replacementIce && site.ice[r.position - 1] === r.replacementIce) {
    r.ice = ice = r.replacementIce
    // Fired and broken rows belong to the departed ice alone.
    r.subs = []
    r.flags.lastFullyBroken = 0
  }
  delete r.replacementIce
  r.pastIce = { uid: ice.uid, bypassed: ice === bypassed }
  if (ice.zone === 'installed') {
    r.flags.passed = (r.flags.passed || 0) + 1
    r.flags['passed:' + ice.uid] = 1
    if (g.deckIncludes('runner', d => !!d.tracksPassedIce) || g.runner.hand.some(t => def(t).tracksPassedIce))
      g.flags['passedRun:' + ice.uid] = g.flags.runs
    if (r.flags.lastFullyBroken && (g.deckIncludes('runner', d => !!d.tracksBrokenIce) || g.rig.some(t => def(t).tracksBrokenIce)))
      r.flags['broken:' + ice.uid] = 1
    if (r.flags.lastFullyBroken && site.ice.at(-1) === ice)
      g.flags.breakOuter = (g.flags.breakOuter || 0) + 1
    // CR 6.9.4a: passing the innermost ice and passing all ice
    // meet their trigger conditions together, before the jack-out window.
    const reactions = r.position === 1 && g.observes('passAllIce')
      ? g.triggers({ event: 'passIce', target: ice, batch: [{ event: 'passIce', target: ice }, { event: 'passAllIce' }] })
      : g.emit('passIce', ice)
    return yield* runTiming.resolve({ ...path, event: 'passIce' }, reactions)
  }
  return yield* leaveIce(path)
}

function* leaveIce(path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.flags.followsIce) {
    path.site = g.servers.find(s => s.id === r.server) ?? path.site
    delete r.flags.followsIce
  }
  if (r.flags.redirected || path.site.id !== r.server) return yield* approachNext(path)
  delete r.flags.keepPosition
  return yield* movement(path)
}

function* movement(path: Path): Flow {
  delete path.offer
  if (path.g.run!.ended) return yield* finishRun(path)
  path.g.run!.phase = 'movement'
  return yield* runTiming.resolve({ ...path, window: 'movement' }, path.g.window('movement'))
}

const onMovementChoice = reply(function* (path: Path, { kind }: { kind: string }): Flow {
  clearIntent(path.g, 'movement')
  if (kind === 'jack-out') return yield* runTiming.resolve({ ...path, event: 'jackOut' }, path.g.jackOut())
  return yield* inward(path)
})

export function movementOptions(g: Match) {
  const r = g.run!
  const site = g.servers.find(s => s.id === r.server)!
  const programCost = g.mod('jackProgram')
  const short = r.flags.gripRunCost > g.runner.hand.length || programCost > 0 && g.rig.filter(t => printed(t)?.type === 'program').length < programCost
  return [
    action('continue', r.position > 1 ? msg('Approach next ice') : msg('Approach {0}', serverName(site.label))),
    ...(r.flags.noJackOut || r.flags.jackUntilEncounter || r.flags.stackJack && g.installed('runner').length < r.flags.stackJack || short ? [] : [
      action('jack-out', r.flags.gripRunCost ? msg('Trash {0} from grip to jack out',r.flags.gripRunCost) : programCost ? msg('Trash a program to jack out') : msg('Jack out')),
    ]),
  ]
}

const jackOut = domainQuestion({ choose: 'jack-out' }, ({ g }: Path) => ({
  side: 'runner',
  phase: 'movement',
  options: movementOptions(g),
}), onMovementChoice)

function* inward(path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.ended) return yield* finishRun(path)
  r.ice = undefined
  r.subs = []
  r.pastIce = undefined
  r.position = Math.max(0, r.position - 1)
  r.phase = r.position ? 'movement' : 'approach-server'
  path.offer = {}
  const window = r.position ? 'inward' : 'approach-server'
  return yield* runTiming.resolve({ ...path, window }, g.window(window, path.offer))
}

function* reachServer({ g, site, previousRun }: Starting): Flow {
  const r = g.run!
  const run = { g, previousRun }
  r.phase = 'success'
  r.flags.reachedServer = 1
  const blockers: Piece[] = []
  if (g.mod('noSuccess', undefined, undefined, p => blockers.push(p))) r.flags.noSuccess = 1
  if (!r.flags.noSuccess && (r.flags.successHQ || r.flags.successRD)) {
    r.server = r.flags.successRD ? 'rd' : 'hq'
    site = g.servers.find(s => s.id === r.server)!
    if (g.mod('noSuccess', undefined, undefined, p => blockers.push(p))) r.flags.noSuccess = 1
  }
  if (r.flags.noSuccess) {
    const origin = r.noSuccessEntry ? { entry: r.noSuccessEntry, action: r.noSuccessAction }
      : r.noSuccessAction ? { ...cardOrigin(r.noSuccessAction, undefined, r.noSuccessAction.uid), action: r.noSuccessAction }
      : blockers.length ? g.resources.originOf(blockers) : ruleOrigin('run')
    g.transcript.from(L.run(L.text('Run on {server} does not count as successful', { server: L.server(site) }), ...g.resources.attribution(blockers)), origin)
  } else {
    if (g.flags['mark:' + r.server]) g.flags.markSuccess = (g.flags.markSuccess || 0) + 1
    r.successful = true
    g.flags.success = (g.flags.success || 0) + 1
    g.flags['success:' + r.server] = (g.flags['success:' + r.server] || 0) + 1
    const outcome = Object.freeze({ kind: 'success', server: r.server, iceAhead: 0 } as const)
    g.report({ kind: 'successfulRun', remote: !central(site.id), outcome }, L.run(L.text('Successful run on {server}', { server: L.server(site) })),
      undefined, undefined, runOutcomeOrigin(r))
    return yield* runTiming.resolve({ ...run, event: 'success' }, g.emit('success', r.source))
  }
  return yield* breachReachedServer(run)
}

function* breachReachedServer(run: Running): Flow {
  const { g } = run
  const r = g.run!
  if (!r.ended && !r.flags.noBreach) return yield* g.breach(r.server, { previousRun: run.previousRun })
  return yield* finishRun(run)
}
