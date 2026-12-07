import { after, ask, domainQuestion, follow } from './effects.ts'
import { creditMessage, labeled, msg, serverName } from './messages.ts'
import * as L from './logMessages.ts'
import type { Flow, Game, Piece, Run, Site } from './api.ts'
import type { Match } from './match.ts'
import type { IceOffer } from './priority.ts'
import type { RunOutcome } from '../types.ts'
import { action, def, title } from './pieces.ts'
import { publicCard, runTraversal } from './projection.ts'
import { bag, central, createRun } from './state.ts'

// Redirecting just before approach skips the new server's ice. Restarting
// outside its ice changes traversal, but a forced encounter must finish first.
export function redirectRun(g: Game, server: string, position: 'inside' | 'outside', caption: L.StructuredLog) {
  const r = g.run!
  const from = r.server, fromIceAhead = runTraversal(g, r).iceAhead
  r.server = server
  if (position === 'outside') {
    r.flags[r.flags.forcedDepth ? 'redirectAfterEncounter' : 'redirected'] = 1
    r.position = g.servers.find(s => s.id === server)!.ice.length
  }
  const redirect = Object.freeze({ from, fromIceAhead, server, iceAhead: runTraversal(g, r).iceAhead })
  g.report({ kind: 'run', side: 'runner', redirect }, caption)
}

// Preserve the actual stopping point before a forced encounter unwinds
// or a run-end ability moves the ice. Success has already been reported
// if an effect ends a successful run before the breach.
export function reportRunStop(g: Match, r: Run, cause?: Piece | 'jack') {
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
  } else if (source) text = L.line(source.owner, 'run', L.text('{card} ends the run', { card: L.card(title(source)) }))
  g.report({ kind: 'run', side: 'runner', outcome }, text)
  r.flags.reportedStop = 1
}

function runRefused(unaffordable: boolean, site: Site, cost: number, clicks: number) {
  const server = L.server(site)
  if (cost && clicks) return L.runner(L.text(unaffordable ? 'Runner can’t pay {credits} and {clicks} to run {server}'
    : 'Runner declines to pay {credits} and {clicks} to run {server}', { credits: L.credits(cost), clicks: L.clicks(clicks), server }))
  return L.runner(cost ? L.text(unaffordable ? 'Runner can’t pay {credits} to run {server}' : 'Runner declines to pay {credits} to run {server}',
    { credits: L.credits(cost), server }) : L.text(unaffordable ? 'Runner can’t pay {clicks} to run {server}'
    : 'Runner declines to pay {clicks} to run {server}', { clicks: L.clicks(clicks), server }))
}

type RunFees = { credits: Piece[]; clicks: Piece[] }

// Menu quotes reuse the active cards across servers. Execution always
// recalculates both costs after the event or ability has been paid for.
export function runCosts(g: Game, server: string, sources = g.activeCards('corp'), fees?: RunFees) {
  let total = 0, clicks = 0
  for (const p of sources) {
    const rule = def(p)
    const restriction = rule.runRestriction?.(g, p, server)
    // Exclude prohibited sites from affordability checks. When an event
    // names one anyway, only the restriction belongs in its prompt and log.
    if (restriction) return { fee: Infinity, clicks, restriction }
    const cost = rule.runCost?.(g, p, server) ?? 0
    if (cost) fees?.credits.push(p)
    total += cost
    const toll = rule.runClicks?.(g, p, server) ?? 0
    if (toll) fees?.clicks.push(p)
    clicks += toll
  }
  return { fee: Math.max(0, total), clicks }
}
type RunAttempt = { g: Match; site: Site; source?: Piece; props?: Partial<Run> }
type Toll = RunAttempt & { cost: number; clicks: number; fees: RunFees }

export function* makeRun(g: Match, server: string, source?: Piece, props?: Partial<Run>): Flow {
  const site = g.servers.find(s => s.id === server)
  if (!site) return
  const attempt = { g, site, source, props }
  if (props?.flags?.freeRun) return yield* beginRun(attempt)
  const fees: RunFees = { credits: [], clicks: [] }
  const { fee: cost, clicks, restriction } = runCosts(g, server, undefined, fees)
  if (!restriction && !cost && !clicks) return yield* beginRun(attempt)
  if (restriction || g.money('runner') < cost || g.runner.clicks < clicks) {
    if (!source) return
    g.logSelection('runner', restriction ? L.run(L.server(site), restriction) : runRefused(true, site, cost, clicks))
    return yield* denyRun({ g, site, source, cost, clicks, restricted: !!restriction })
  }
  const toll = { ...attempt, cost, clicks, fees }
  if (!source) return yield* payToll(toll)
  return yield* offerToll(toll)
}

function runPrice(cost: number, clicks: number) {
  const time = clicks === 1 ? msg('{0} click', clicks) : msg('{0} clicks', clicks)
  return !cost ? time : !clicks ? creditMessage(cost) : msg('{0} and {1}', creditMessage(cost), time)
}

const runDenied = after('run', 'unaffordable', function* (): Flow {})
const confirmToll = after('run', 'confirmToll', function* (toll: Toll, accepted: boolean): Flow {
  if (accepted) return yield* payToll(toll)
  const { g, site, cost, clicks } = toll
  g.logSelection('runner', runRefused(false, site, cost, clicks))
})

const offerToll = ask('run', 'pay-toll', ({ g, site, source, cost, clicks }: Toll) =>
  g.yes('runner', msg('Pay {0} to run {1}?', runPrice(cost, clicks), serverName(site.label)), source), confirmToll)

type Denied = { g: Match; site: Site; source: Piece; cost: number; clicks: number; restricted: boolean }
const denyRun = ask('run', 'denied', ({ g, site, source, cost, clicks, restricted }: Denied) => {
  const prompt = restricted ? runCosts(g, site.id).restriction!
    : msg('You can’t pay {0} to run {1}.', runPrice(cost, clicks), serverName(site.label))
  return g.choose('runner', prompt, [{ value: 'skip', ...labeled(msg('Continue without running')) }], source)
}, runDenied)

type ClickToll = RunAttempt & { clicks: number; clickFees: Piece[] }

function* payToll({ cost, fees, ...attempt }: Toll): Flow {
  const remaining = { ...attempt, clickFees: fees.clicks }
  if (!cost) return yield* spendRunClicks(remaining)
  return yield* follow(attempt.g.payFee(cost, fees.credits, 'run'), afterToll, remaining)
}

const afterToll = after('run', 'payToll', spendRunClicks)
function* spendRunClicks({ clicks, clickFees, ...attempt }: ClickToll): Flow {
  if (clicks) attempt.g.spendClicks('runner', clicks, clickFees)
  return yield* beginRun(attempt)
}

type Running = { g: Match; previousRun?: Run }
type Starting = Running & { site: Site }

function* beginRun({ g, site, source, props }: RunAttempt): Flow {
  const server = site.id
  const r = createRun(server, { source, position: site.ice.length, ...props })
  const previousRun = g.run
  g.run = r
  r.credits += g.corp.badPub
  g.resources.record('runner', 'runCredits', g.corp.badPub, 'Bad publicity')
  const publicSource = publicCard(source)
  if (publicSource) r.publicSource = Object.freeze({ uid: source.uid, id: source.id })
  const start = Object.freeze({
    server,
    ...(g.corp.badPub && { badPub: g.corp.badPub }),
    ...(publicSource && { sourceUid: source.uid, sourceId: source.id }),
  })
  const via = publicSource && L.card(title(source))
  g.report({ kind: 'run', side: 'runner', start }, L.run(L.text('Runner runs {server}', { server: L.server(site) }), via))
  g.flags.runs = (g.flags.runs || 0) + 1
  g.flags['ran:' + server] = (g.flags['ran:' + server] || 0) + 1
  g.heistEffects?.runStart(g)
  return yield* follow(g.emit('runStart', source), afterRunStart, { g, previousRun, site })
}

const afterRunStart = after('event', 'runStart', function* ({ site, ...run }: Starting): Flow {
  const { g } = run
  const r = g.run!
  r.position = site.ice.length
  const path = { ...run, site, offer: {} }
  return yield* follow(g.window('initiation', path.offer), afterInitiation, path)
})

function* endRun({ g, previousRun }: Running): Flow {
  const r = g.run!
  const run = { g, previousRun }
  r.phase = 'run-end'
  r.flags.remainingCredits = r.credits
  g.resources.record('runner', 'runCredits', -r.credits, 'Run ends', { reason: 'expired' })
  r.credits = 0
  if (r.successful) g.log(L.run(L.msg('Run ends · successful')))
  else if (r.ended) reportRunStop(g, r) // Also covers a vanished server.
  else g.log(L.run(L.msg('Run ends')))
  if (g.heistEffects) return yield* follow(g.heistEffects.runEnd(g), afterHeist, run)
  return yield* endReactions(run)
}

const afterHeist = after('run', 'heistPayout', endReactions)
function* endReactions({ g, previousRun }: Running): Flow {
  return yield* follow(g.emit('runEnd', g.run!.source), afterRunEnd, { g, previousRun })
}

const afterRunEnd = after('event', 'runEnd', function* ({ g, previousRun }: Running): Flow {
  g.run = previousRun
})

// The same movement window can lead inward, restart on another server
// or end the run. Keep the original site until any redirect is resolved.
type Path = Starting & { offer?: IceOffer }

const afterInitiation = after('run', 'initiation', approachNext)
function* approachNext(path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.ended) return yield* endRun(path)
  r.pastIce = undefined
  if (r.flags.redirected) {
    path.offer = {}
    r.ice = undefined
    r.flags.redirected = 0
  }
  if (path.site.id !== r.server) {
    const next = g.servers.find(s => s.id === r.server)
    if (!next) {
      r.ended = true
      return yield* endRun(path)
    }
    path.site = next
  }
  const ice = path.site.ice[r.position - 1]
  if (!ice) {
    r.position = 0
    return yield* movement(path)
  }
  r.ice = ice
  delete r.replacementIce
  r.flags.lastFullyBroken = 0
  r.phase = 'approach-ice'
  r.subs = []
  r.boosts = bag()
  r.flags.bypass = 0
  r.flags.noEtr = 0
  if (path.offer?.declined && g.observes('approachIce', ice)) path.offer = {}
  return yield* follow(g.emit('approachIce', ice), afterApproach, path)
}

const afterApproach = after('event', 'approachIce', function* (path: Path): Flow {
  return yield* follow(path.g.window('approach-ice', path.offer), afterApproachWindow, path)
})

const afterApproachWindow = after('run', 'approachWindow', function* (path: Path): Flow {
  const { g, site, previousRun } = path
  const r = g.run!
  if (r.flags.redirected) return yield* approachNext(path)
  if (r.ice!.rezzed && !r.ended) return yield* g.encounterIce(r.ice!, site, previousRun)
  return yield* passIce(path)
})

export function* passIce(path: Path): Flow {
  const { g, site } = path
  const r = g.run!
  let ice = r.ice!
  if (r.ended) return yield* endRun(path)
  if (r.flags.redirected) return yield* approachNext(path)
  r.phase = 'movement'
  const bypassed = r.flags.bypass ? ice : undefined
  // CR 6.2.7c, 6.6.2: a swap to HQ ends the encounter with
  // the old ice, but the Runner passes the new ice in its position.
  if (r.replacementIce && site.ice[r.position - 1] === r.replacementIce) {
    r.ice = ice = r.replacementIce
    r.flags.lastFullyBroken = 0
  }
  delete r.replacementIce
  r.pastIce = { uid: ice.uid, bypassed: ice === bypassed }
  if (ice.zone === 'installed') {
    r.flags.passed = (r.flags.passed || 0) + 1
    r.flags['passed:' + ice.uid] = 1
    if (r.flags.lastFullyBroken && site.ice.at(-1) === ice)
      g.flags.breakOuter = (g.flags.breakOuter || 0) + 1
    return yield* follow(g.emit('passIce', ice), afterPass, path)
  }
  return yield* leaveIce(path)
}

const afterPass = after('event', 'passIce', leaveIce)
function* leaveIce(path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.flags.followsIce) {
    path.site = g.servers.find(s => s.id === r.server) ?? path.site
    delete r.flags.followsIce
  }
  if (path.site.id !== r.server) return yield* approachNext(path)
  delete r.flags.keepPosition
  return yield* movement(path)
}

function* movement(path: Path): Flow {
  delete path.offer
  if (path.g.run!.ended) return yield* endRun(path)
  path.g.run!.phase = 'movement'
  return yield* follow(path.g.window('movement'), afterMovement, path)
}

const afterMovement = after('run', 'movement', function* (path: Path): Flow {
  if (path.g.run!.ended) return yield* endRun(path)
  if (path.g.run!.flags.redirected) return yield* approachNext(path)
  return yield* jackOut(path)
})

const onMovementChoice = after('run', 'movementChoice', function* (path: Path, jack: number): Flow {
  if (jack) return yield* follow(path.g.jackOut(), afterJackOut, path)
  return yield* inward(path)
})

const jackOut = domainQuestion('run', 'jackOut', ({ g, site }: Path) => ({
  side: 'runner',
  phase: 'movement',
  options: [
    action('continue', g.run!.position > 1 ? msg('Approach next ice') : msg('Approach {0}', serverName(site.label))),
    action('jack-out', msg('Jack out')),
  ],
}), onMovementChoice)

const afterJackOut = after('run', 'jackOutAttempt', inward)
function* inward(path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.ended) return yield* endRun(path)
  r.ice = undefined
  r.subs = []
  r.pastIce = undefined
  r.position = Math.max(0, r.position - 1)
  r.phase = r.position ? 'movement' : 'approach-server'
  path.offer = {}
  return yield* follow(g.window(r.position ? 'inward' : 'approach-server', path.offer), afterInward, path)
}

const afterInward = after('run', 'inward', function* (path: Path): Flow {
  const { g } = path
  const r = g.run!
  if (r.position || r.flags.redirected) return yield* approachNext(path)
  if (r.ended) return yield* endRun(path)
  return yield* follow(g.emit('beforeApproach'), beforeServer, path)
})

const beforeServer = after('event', 'beforeApproach', function* (path: Path): Flow {
  const { g } = path
  const r = g.run!
  path.site = g.servers.find(s => s.id === r.server) ?? path.site
  if (r.position || r.flags.redirected) return yield* approachNext(path)
  if (r.ended) return yield* endRun(path)
  const key = 'approach:' + r.server
  r.flags[key] = (r.flags[key] || 0) + 1
  return yield* follow(g.emit('approachServer'), afterApproachServer, path)
})

const afterApproachServer = after('event', 'approachServer', function* (path: Path): Flow {
  if (path.g.run!.position || path.g.run!.flags.redirected) return yield* approachNext(path)
  if (path.g.run!.ended) return yield* endRun(path)
  return yield* reachServer(path)
})

function* reachServer({ g, site, previousRun }: Starting): Flow {
  const r = g.run!
  const run = { g, previousRun }
  r.phase = 'success'
  r.flags.reachedServer = 1
  const blockers: Piece[] = []
  if (g.mod('noSuccess', undefined, undefined, p => blockers.push(p))) r.flags.noSuccess = 1
  if (r.flags.noSuccess) {
    g.log(L.run(L.text('Run on {server} does not count as successful', { server: L.server(site) }), ...g.resources.attribution(blockers)))
  } else {
    if (g.flags['mark:' + r.server]) g.flags.markSuccess = (g.flags.markSuccess || 0) + 1
    r.successful = true
    g.flags.success = (g.flags.success || 0) + 1
    g.flags['success:' + r.server] = (g.flags['success:' + r.server] || 0) + 1
    const outcome = Object.freeze({ kind: 'success', server: r.server, iceAhead: 0 } as const)
    g.report({ kind: 'successfulRun', remote: !central(site.id), outcome }, L.run(L.text('Successful run on {server}', { server: L.server(site) })))
    return yield* follow(g.emit('success', r.source), afterSuccess, run)
  }
  return yield* breachReachedServer(run)
}

const afterSuccess = after('event', 'success', function* (run: Running): Flow {
  const { g } = run
  const r = g.run!
  if (r.ended || r.flags.noBreach) return yield* endRun(run)
  if (r.successful) return yield* follow(g.emit('replaceBreach', r.source), afterReplacement, run)
  return yield* breachReachedServer(run)
})

const afterReplacement = after('event', 'replaceBreach', breachReachedServer)
const afterBreach = after('run', 'breach', endRun)
function* breachReachedServer(run: Running): Flow {
  const { g } = run
  const r = g.run!
  if (!r.ended && !r.flags.noBreach) return yield* follow(g.breach(r.server), afterBreach, run)
  return yield* endRun(run)
}
