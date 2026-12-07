import { after, follow, question, request } from './effects.ts'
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
type RunAttempt = { g: Match; server: string; site: Site; source?: Piece; props?: Partial<Run> }
type Toll = { attempt: RunAttempt; cost: number; clicks: number; fees: RunFees }

export function* makeRun(g: Match, server: string, source?: Piece, props?: Partial<Run>): Flow {
  const site = g.servers.find(s => s.id === server)
  if (!site) return
  const attempt = { g, server, site, source, props }
  if (props?.flags?.freeRun) return yield* beginRun(attempt)
  const fees: RunFees = { credits: [], clicks: [] }
  const { fee: cost, clicks, restriction } = runCosts(g, server, undefined, fees)
  if (restriction) return yield* denyRun(attempt, restriction, L.run(L.server(site), restriction))
  if (!cost && !clicks) return yield* beginRun(attempt)
  const toll = { attempt, cost, clicks, fees }
  const time = clicks === 1 ? msg('{0} click', clicks) : msg('{0} clicks', clicks)
  const price = !cost ? time : !clicks ? creditMessage(cost) : msg('{0} and {1}', creditMessage(cost), time)
  // An event can spend the last click or credits before the run begins.
  if (g.money('runner') < cost || g.runner.clicks < clicks) {
    const notice = msg('You can’t pay {0} to run {1}.', price, serverName(site.label))
    return yield* denyRun(attempt, notice, runRefused(true, site, cost, clicks))
  }
  if (!source) return yield* payToll(toll)
  const confirm = g.yes('runner', msg('Pay {0} to run {1}?', price, serverName(site.label)), source)
  return yield* follow(confirm, confirmToll, toll)
}

function* denyRun({ g, source }: RunAttempt, prompt: L.Message, line: L.StructuredLog): Flow {
  if (!source) return
  g.logSelection('runner', line)
  const notice = g.choose('runner', prompt, [{ value: 'skip', ...labeled(msg('Continue without running')) }], source)
  return yield* follow(notice, runDenied, {})
}

const runDenied = after('run', 'unaffordable', function* (): Flow {})
const confirmToll = after('run', 'confirmToll', function* (toll: Toll, accepted: boolean): Flow {
  if (accepted) return yield* payToll(toll)
  const { attempt: { g, site }, cost, clicks } = toll
  g.logSelection('runner', runRefused(false, site, cost, clicks))
})

function* payToll(toll: Toll): Flow {
  const { attempt: { g }, cost, fees } = toll
  if (!cost) return yield* spendRunClicks(toll)
  return yield* follow(g.payFee(cost, fees.credits, 'run'), afterToll, toll)
}

const afterToll = after('run', 'payToll', spendRunClicks)
function* spendRunClicks({ attempt, clicks, fees }: Toll): Flow {
  if (clicks) attempt.g.spendClicks('runner', clicks, fees.clicks)
  return yield* beginRun(attempt)
}

type Running = { g: Match; r: Run; source?: Piece; previousRun?: Run }
type Starting = Running & { site: Site }

function* beginRun({ g, server, site, source, props }: RunAttempt): Flow {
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
  return yield* follow(g.emit('runStart', source), afterRunStart, { g, r, source, previousRun, site })
}

const afterRunStart = after('run', 'runStart', function* ({ site, ...run }: Starting): Flow {
  const { g, r } = run
  r.position = site.ice.length
  const path = { g, r, site, offer: {} }
  const traversal = follow(g.window('initiation', path.offer), afterInitiation, path)
  return yield* follow(traversal, afterTraversal, run)
})

const afterTraversal = after('run', 'traversal', function* (run: Running, destination: Site): Flow {
  const { g, r, source } = run
  if (r.ended) return yield* endRun(run)
  return yield* follow(reachServer(g, r, destination, source), afterServer, run)
})

const afterServer = after('run', 'server', endRun)
function* endRun(run: Running): Flow {
  const { g, r } = run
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
function* endReactions({ g, source, previousRun }: Running): Flow {
  return yield* follow(g.emit('runEnd', source), afterRunEnd, { g, previousRun })
}

const afterRunEnd = after('run', 'runEnd', function* ({ g, previousRun }: Pick<Running, 'g' | 'previousRun'>): Flow {
  g.run = previousRun
})

// The same movement window can lead inward, restart on another server
// or end the run. Keep the original site until any redirect is resolved.
type Path = { g: Match; r: Run; site: Site; offer: IceOffer }
type Approach = { path: Path; ice: Piece }

const afterInitiation = after('run', 'initiation', approachNext)
function* approachNext(path: Path): Flow<Site> {
  const { g, r } = path
  if (r.ended) return path.site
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
      return path.site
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
  if (path.offer.declined && g.observes('approachIce', ice)) path.offer = {}
  return yield* follow(g.emit('approachIce', ice), afterApproach, { path, ice })
}

const afterApproach = after('run', 'approachIce', function* ({ path, ice }: Approach): Flow<Site> {
  const { g, r, offer } = path
  return yield* follow(g.window('approach-ice', offer), afterApproachWindow, { path, ice: r.ice ?? ice })
})

const afterApproachWindow = after('run', 'approachWindow', function* ({ path, ice }: Approach): Flow<Site> {
  const { g, r } = path
  if (r.flags.redirected) return yield* approachNext(path)
  ice = r.ice ?? ice
  if (ice.rezzed && !r.ended) return yield* follow(g.encounterIce(ice), afterEncounter, { path, ice })
  return yield* passIce({ path, ice })
})

const afterEncounter = after('run', 'encounter', passIce)
function* passIce({ path, ice }: Approach): Flow<Site> {
  const { g, r, site } = path
  if (r.ended) return site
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

const afterPass = after('run', 'passIce', leaveIce)
function* leaveIce(path: Path): Flow<Site> {
  const { g, r } = path
  if (r.flags.followsIce) {
    path.site = g.servers.find(s => s.id === r.server) ?? path.site
    delete r.flags.followsIce
  }
  if (path.site.id !== r.server) return yield* approachNext(path)
  delete r.flags.keepPosition
  return yield* movement(path)
}

function* movement(path: Path): Flow<Site> {
  if (path.r.ended) return path.site
  path.r.phase = 'movement'
  return yield* follow(path.g.window('movement'), afterMovement, path)
}

const jackOut = question('run', 'jackOut', ({ r, site }: Path) => ({
  side: 'runner',
  phase: 'movement',
  options: [
    action('continue', r.position > 1 ? msg('Approach next ice') : msg('Approach {0}', serverName(site.label))),
    action('jack-out', msg('Jack out')),
  ],
}))

const afterMovement = after('run', 'movement', function* (path: Path): Flow<Site> {
  if (path.r.ended) return path.site
  if (path.r.flags.redirected) return yield* approachNext(path)
  return yield* follow(request(jackOut, path), onMovementChoice, path)
})

const onMovementChoice = after('run', 'movementChoice', function* (path: Path, jack: number): Flow<Site> {
  if (jack) return yield* follow(path.g.jackOut(), afterJackOut, path)
  return yield* inward(path)
})

const afterJackOut = after('run', 'jackOutAttempt', inward)
function* inward(path: Path): Flow<Site> {
  const { g, r } = path
  if (r.ended) return path.site
  r.ice = undefined
  r.subs = []
  r.pastIce = undefined
  r.position = Math.max(0, r.position - 1)
  r.phase = r.position ? 'movement' : 'approach-server'
  path.offer = {}
  return yield* follow(g.window(r.position ? 'inward' : 'approach-server', path.offer), afterInward, path)
}

const afterInward = after('run', 'inward', function* (path: Path): Flow<Site> {
  const { g, r } = path
  if (r.position || r.flags.redirected) return yield* approachNext(path)
  if (r.ended) return path.site
  return yield* follow(g.emit('beforeApproach'), beforeServer, path)
})

const beforeServer = after('run', 'beforeApproach', function* (path: Path): Flow<Site> {
  const { g, r } = path
  path.site = g.servers.find(s => s.id === r.server) ?? path.site
  if (r.position || r.flags.redirected) return yield* approachNext(path)
  if (r.ended) return path.site
  const key = 'approach:' + r.server
  r.flags[key] = (r.flags[key] || 0) + 1
  return yield* follow(g.emit('approachServer'), afterApproachServer, path)
})

const afterApproachServer = after('run', 'approachServer', function* (path: Path): Flow<Site> {
  if (path.r.position || path.r.flags.redirected) return yield* approachNext(path)
  return path.site
})

function* reachServer(g: Match, r: Run, site: Site, source?: Piece): Flow {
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
    return yield* follow(g.emit('success', source), afterSuccess, { g, r, source })
  }
  return yield* breachReachedServer({ g, r })
}

const afterSuccess = after('run', 'success', function* ({ g, r, source }: Omit<Running, 'previousRun'>): Flow {
  if (r.ended || r.flags.noBreach) return
  if (r.successful) return yield* follow(g.emit('replaceBreach', source), afterReplacement, { g, r })
  return yield* breachReachedServer({ g, r })
})

const afterReplacement = after('run', 'replaceBreach', breachReachedServer)
function* breachReachedServer({ g, r }: Pick<Running, 'g' | 'r'>): Flow {
  if (!r.ended && !r.flags.noBreach) return yield* g.breach(r.server)
}
