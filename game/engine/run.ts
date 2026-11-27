import type { Flow, Game, Piece, Run, Site } from './api.ts'
import type { Match } from './match.ts'
import { action, def, title } from './pieces.ts'
import { isVisible } from './projection.ts'
import { bag, central, createRun, other } from './state.ts'

export function runFee(g: Match, server: string, fees?: Piece[]) {
  let total = g.mod(central(server) ? 'runCost:' + server : 'runCost:remote', undefined, undefined, fees)
  for (const p of g.activeCards('corp')) {
    const cost = def(p).runCost?.(g, p, server) ?? 0
    if (cost) fees?.push(p)
    total += cost
  }
  return Math.max(0, total)
}
export function runClicks(g: Game, server: string) {
  return g.activeCards('corp').reduce((n, p) => n + (def(p).runClicks?.(g, p, server) ?? 0), 0)
}
export function* makeRun(g: Match, server: string, source?: Piece, props?: Partial<Run>): Flow {
  const site = g.servers.find((s) => s.id === server)
  if (!site) return
  if (!props?.flags?.freeRun) {
    const fees: Piece[] = []
    const cost = runFee(g, server, fees),
      clicks = runClicks(g, server)
    if (g.money('runner') < cost || g.runner.clicks < clicks) return
    if (
      source &&
      (cost || clicks) &&
      !(yield* g.yes('runner', 'Pay ' + cost + ' credits and ' + clicks + ' clicks to run?', source))
    )
      return
    if (cost) yield* g.payFee(cost, fees, 'run')
    g.runner.clicks -= clicks
  }
  const r = createRun(server, { source, position: site.ice.length, ...props })
  const previousRun = g.run
  g.run = r
  r.credits += g.corp.badPub
  g.resources.record('runner', 'runCredits', g.corp.badPub, 'Bad publicity')
  const publicSource = source && source.zone !== 'deck' && source.zone !== 'hand' &&
    isVisible(other(source.owner), source)
  const start = Object.freeze(publicSource ? { server, sourceUid: source.uid, sourceId: source.id } : { server })
  const via = publicSource ? ' · ' + title(source) : ''
  g.report({ kind: 'run', side: 'runner', start }, 'Runner runs ' + site.label + via)
  g.flags.runs = (g.flags.runs || 0) + 1
  g.flags['ran:' + server] = (g.flags['ran:' + server] || 0) + 1
  yield* g.emit('runStart', source)
  r.position = site.ice.length
  yield* g.window('initiation')
  const destination = yield* traverse(g, r, site)
  if (!r.ended) yield* reachServer(g, r, destination, source)
  r.phase = 'run-end'
  r.flags.remainingCredits = r.credits
  g.resources.record('runner', 'runCredits', -r.credits, 'Run ends')
  r.credits = 0
  g.log(r.successful ? 'Run ends · successful' : 'Run ends')
  yield* g.emit('runEnd', source)
  g.run = previousRun
}

function* traverse(g: Match, r: Run, site: Site): Flow<Site> {
  while (!r.ended) {
    r.pastIce = false
    if (r.flags.redirected) {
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
      yield* g.emit('approachIce', ice)
      ice = r.ice ?? ice
      yield* g.window('approach-ice')
      if (r.flags.redirected) continue
      ice = r.ice ?? ice
      if (ice.rezzed && !r.ended) yield* g.encounterIce(ice)
      if (r.ended) break
      if (r.flags.redirected) continue
      r.phase = 'movement'
      r.pastIce = true
      // CR 6.2.7c, 6.6.2: a swap to HQ ends the encounter with
      // the old ice, but the Runner passes the new ice in its position.
      if (r.replacementIce && site.ice[r.position - 1] === r.replacementIce) {
        r.ice = ice = r.replacementIce
        r.flags.lastFullyBroken = 0
      }
      delete r.replacementIce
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
    r.pastIce = false
    r.position = Math.max(0, r.position - 1)
    r.phase = r.position ? 'movement' : 'approach-server'
    yield* g.window(r.position ? 'inward' : 'approach-server')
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
  if (g.mod('noSuccess')) r.flags.noSuccess = 1
  if (!r.flags.noSuccess) {
    if (g.flags['mark:' + r.server]) g.flags.markSuccess = (g.flags.markSuccess || 0) + 1
    r.successful = true
    g.flags.success = (g.flags.success || 0) + 1
    g.flags['success:' + r.server] = (g.flags['success:' + r.server] || 0) + 1
    g.report({ kind: 'successfulRun', remote: !central(site.id) }, 'Successful run on ' + site.label)
    yield* g.emit('success', source)
  }
  if (!r.ended && !r.flags.noBreach && r.successful) yield* g.emit('replaceBreach', source)
  if (!r.ended && !r.flags.noBreach) yield* g.breach(r.server)
}
