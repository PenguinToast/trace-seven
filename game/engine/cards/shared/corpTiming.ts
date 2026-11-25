import { registry, type Game, type SmartContext } from '../../api.ts'

export function beforeDraw({ game, window }: SmartContext) {
  return game.active === 'corp' && window === 'start-window'
}

export function threatened({ game, window, source }: SmartContext) {
  return window === 'approach-server' && !!game.run && source.server === game.run.server
}

export function approachingCentral({ game, window }: SmartContext) {
  const server = game.run?.server
  return window === 'approach-server' && (server === 'rd' || server === 'hq' || server === 'archives')
}

export function beforeIceOrAccess({ game, window }: SmartContext) {
  return (window === 'initiation' && !!game.run?.position) || window === 'approach-server'
}

// A forced encounter may be the last chance to act once the Runner has
// already reached the server.
export function endRunWindow({ game, window }: SmartContext) {
  return (
    !game.run?.flags.noEtr &&
    (window === 'approach-server' || (window === 'encounter-ice' && !!game.run?.flags.forcedDepth))
  )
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
