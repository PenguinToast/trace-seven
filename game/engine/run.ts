import type { Flow, Game, Piece, Run, Site } from './api.ts'
import type { Match } from './match.ts'
import type { IceOffer } from './priority.ts'
import type { RunOutcome } from '../types.ts'
import { action, clickText, creditText, def, title } from './pieces.ts'
import { publicCard, runTraversal } from './projection.ts'
import { bag, central, createRun } from './state.ts'

// Redirecting just before approach skips the new server's ice. Restarting
// outside its ice changes traversal, but a forced encounter must finish first.
export function redirectRun(g: Game, server: string, position: 'inside' | 'outside', caption: string) {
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
  let text = 'Run ends'
  if (kind === 'jack') {
    const site = g.servers.find(s => s.id === r.server)
    text = 'Runner jacks out' + (site ? ' of ' + site.label : '')
  } else if (source) text = title(source) + ' ends the run'
  g.report({ kind: 'run', side: 'runner', outcome }, text)
  r.flags.reportedStop = 1
}

type RunFees = { credits: Piece[]; clicks: Piece[] }

// Menu quotes reuse the active cards across servers. Execution always
// recalculates both costs after the event or ability has been paid for.
export function runCosts(g: Game, server: string, sources = g.activeCards('corp'), fees?: RunFees) {
  let total = 0, clicks = 0
  for (const p of sources) {
    const rule = def(p)
    const cost = rule.runCost?.(g, p, server) ?? 0
    if (cost) fees?.credits.push(p)
    total += cost
    const toll = rule.runClicks?.(g, p, server) ?? 0
    if (toll) fees?.clicks.push(p)
    clicks += toll
  }
  return { fee: Math.max(0, total), clicks }
}
export function* makeRun(g: Match, server: string, source?: Piece, props?: Partial<Run>): Flow {
  const site = g.servers.find((s) => s.id === server)
  if (!site) return
  if (!props?.flags?.freeRun) {
    const fees: RunFees = { credits: [], clicks: [] }
    const { fee: cost, clicks } = runCosts(g, server, undefined, fees)
    if (cost || clicks) {
      const price = [cost && creditText(cost), clicks && clickText(clicks)]
        .filter(Boolean).join(' and ')
      // An event can spend the last click or credits before the run begins.
      // Explain why the run failed even if the destination was automatic.
      if (g.money('runner') < cost || g.runner.clicks < clicks) {
        if (source) {
          g.logSelection('runner', 'Runner can’t pay ' + price + ' to run ' + site.label)
          yield* g.choose('runner', 'You can’t pay ' + price + ' to run ' + site.label + '.',
            [{ value: 'skip', label: 'Continue without running' }], source)
        }
        return
      }
      if (source && !(yield* g.yes('runner', 'Pay ' + price + ' to run ' + site.label + '?', source))) {
        g.logSelection('runner', 'Runner declines to pay ' + price + ' to run ' + site.label)
        return
      }
    }
    if (cost) yield* g.payFee(cost, fees.credits, 'run')
    if (clicks) g.spendClicks('runner', clicks, fees.clicks)
  }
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
  const via = publicSource ? ' · ' + title(source) : ''
  g.report({ kind: 'run', side: 'runner', start }, 'Runner runs ' + site.label + via)
  g.flags.runs = (g.flags.runs || 0) + 1
  g.flags['ran:' + server] = (g.flags['ran:' + server] || 0) + 1
  g.heistEffects?.runStart(g)
  yield* g.emit('runStart', source)
  r.position = site.ice.length
  const destination = yield* traverse(g, r, site)
  if (!r.ended) yield* reachServer(g, r, destination, source)
  r.phase = 'run-end'
  r.flags.remainingCredits = r.credits
  g.resources.record('runner', 'runCredits', -r.credits, 'Run ends', { reason: 'expired' })
  r.credits = 0
  if (r.successful) g.log('Run ends · successful')
  else if (r.ended) reportRunStop(g, r) // Also covers a vanished server.
  else g.log('Run ends')
  if (g.heistEffects) yield* g.heistEffects.runEnd(g)
  yield* g.emit('runEnd', source)
  g.run = previousRun
}

function* traverse(g: Match, r: Run, site: Site): Flow<Site> {
  let offer: IceOffer = {}
  yield* g.window('initiation', offer)
  while (!r.ended) {
    r.pastIce = undefined
    if (r.flags.redirected) {
      offer = {}
      r.ice = undefined
      r.flags.redirected = 0
    }
    if (site.id !== r.server) {
      const next = g.servers.find((s) => s.id === r.server)
      if (!next) {
        r.ended = true
        break
      }
      site = next
    }
    let ice = site.ice[r.position - 1]
    if (ice) {
      r.ice = ice
      delete r.replacementIce
      r.flags.lastFullyBroken = 0
      r.phase = 'approach-ice'
      r.subs = []
      r.boosts = bag()
      r.flags.bypass = 0
      r.flags.noEtr = 0
      if (offer.declined && g.observes('approachIce', ice)) offer = {}
      yield* g.emit('approachIce', ice)
      ice = r.ice ?? ice
      yield* g.window('approach-ice', offer)
      if (r.flags.redirected) continue
      ice = r.ice ?? ice
      if (ice.rezzed && !r.ended) yield* g.encounterIce(ice)
      if (r.ended) break
      if (r.flags.redirected) continue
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
        yield* g.emit('passIce', ice)
      }
      if (r.flags.followsIce) {
        site = g.servers.find((s) => s.id === r.server) ?? site
        delete r.flags.followsIce
      }
      if (site.id !== r.server) continue
      delete r.flags.keepPosition
    } else r.position = 0
    if (r.ended) break
    r.phase = 'movement'
    yield* g.window('movement')
    if (r.ended) break
    if (r.flags.redirected) continue
    const jack = yield {
      side: 'runner',
      phase: 'movement',
      options: [
        action('continue', r.position > 1 ? 'Approach next ice' : 'Approach ' + site.label),
        action('jack-out', 'Jack out'),
      ],
    }
    if (jack) {
      yield* g.jackOut()
      if (r.ended) break
    }
    r.ice = undefined
    r.subs = []
    r.pastIce = undefined
    r.position = Math.max(0, r.position - 1)
    r.phase = r.position ? 'movement' : 'approach-server'
    offer = {}
    yield* g.window(r.position ? 'inward' : 'approach-server', offer)
    if (!r.position && !r.flags.redirected && !r.ended) {
      yield* g.emit('beforeApproach')
      site = g.servers.find((s) => s.id === r.server) ?? site
    }
    if (r.position || r.flags.redirected) continue
    if (!r.ended) {
      const key = 'approach:' + r.server
      r.flags[key] = (r.flags[key] || 0) + 1
      yield* g.emit('approachServer')
    }
    if (r.position || r.flags.redirected) continue
    break
  }
  return site
}

function* reachServer(g: Match, r: Run, site: Site, source?: Piece): Flow {
  r.phase = 'success'
  r.flags.reachedServer = 1
  const blockers: Piece[] = []
  if (g.mod('noSuccess', undefined, undefined, p => blockers.push(p))) r.flags.noSuccess = 1
  if (r.flags.noSuccess) {
    g.log('Run on ' + site.label + ' does not count as successful' + g.resources.attribution(blockers))
  } else {
    if (g.flags['mark:' + r.server]) g.flags.markSuccess = (g.flags.markSuccess || 0) + 1
    r.successful = true
    g.flags.success = (g.flags.success || 0) + 1
    g.flags['success:' + r.server] = (g.flags['success:' + r.server] || 0) + 1
    const outcome = Object.freeze({ kind: 'success', server: r.server, iceAhead: 0 } as const)
    g.report({ kind: 'successfulRun', remote: !central(site.id), outcome }, 'Successful run on ' + site.label)
    yield* g.emit('success', source)
  }
  if (!r.ended && !r.flags.noBreach && r.successful) yield* g.emit('replaceBreach', source)
  if (!r.ended && !r.flags.noBreach) yield* g.breach(r.server)
}
