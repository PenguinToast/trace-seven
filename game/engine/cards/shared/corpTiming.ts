import { registry, type Game, type SmartContext } from '../../api.ts'
import { accessRoots, approachServers, breachServers, mayAccess, maySteal } from '../../approach.ts'

export function beforeDraw({ game, window }: SmartContext) {
  return game.active === 'corp' && window === 'start-window'
}

export function threatened({ game, window, source }: SmartContext) {
  return window === 'approach-server' && accessRoots(game).some(s => s.id === source.server)
}

// These replacements still expose or move cards on top of R&D or in HQ.
// A draw or shuffle before success can defend them without a normal breach.
export function threatenedPiles(g: Game) {
  const piles = breachServers(g).filter(id =>
    (id === 'rd' && g.corp.deck.length) || (id === 'hq' && g.corp.hand.length) ||
    (id === 'archives' && g.corp.discard.length))
  const r = g.run
  if (r?.server === 'rd' && ((r.source?.id === 'khusyuk' && mayAccess(g)) ||
      (r.source?.id === 'stargate' && g.corp.deck.length))) piles.push('rd')
  if (r?.server === 'hq' && r.source?.id === 'burner' && g.corp.hand.length) piles.push('hq')
  return piles
}

export function approachingCentral({ game, window }: SmartContext) {
  return window === 'approach-server' && !!threatenedPiles(game).length
}

export function beforeSteal({ game, window }: SmartContext) {
  return window === 'approach-server' && maySteal(game)
}

export function firstSteal(ctx: SmartContext) {
  return !ctx.game.flags.score && !ctx.game.flags.steal && beforeSteal(ctx)
}

// Anoetic Void checks both costs at approach, before access. A visible
// shortfall can make a normally unrelated draw or cash-out urgent.
export function supplyVoid({ game, window }: SmartContext, cost: 'cards' | 'credits') {
  if (window !== 'approach-server') return false
  if ((cost === 'cards' ? game.corp.hand.length : game.money('corp')) >= 2) return false
  const servers = approachServers(game)
  return game.activeCards('corp').some(t => t.id === 'anoetic_void' && !!t.server && servers.includes(t.server))
}

export function beforeIceOrAccess({ game, window }: SmartContext) {
  return (window === 'initiation' && !!game.run?.position) || window === 'approach-server'
}

// A forced encounter may be the last chance to act once the Runner has
// already reached the server.
export function endRunWindow({ game, window }: SmartContext) {
  return window === 'approach-server' || (window === 'encounter-ice' && !!game.run?.flags.forcedDepth)
}

// An advancement placed before turn-start triggers can pay off immediately.
export function earlyAdvance(game: Game, server?: string) {
  return game.servers.some(
    (s) =>
      (!server || s.id === server) &&
      s.root.some((p) => p.rezzed && registry[p.id].usesAdvancementsAtTurnStart),
  )
}

export function advanceRoot(ctx: SmartContext) {
  return beforeDraw(ctx) ? earlyAdvance(ctx.game, ctx.source.server) : threatened(ctx)
}
