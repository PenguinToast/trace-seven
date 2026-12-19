import { registry, type Definition, type Game, type Piece, type SmartContext } from '../../api.ts'
import { attacks } from './resources.ts'
import { accessRoots, approachServers, breachServers, mayAccess, maySteal } from '../../approach.ts'

// A defense and its bluff should agree on what the incoming ice can do.
// Only the real rez can check the location of a specific installed card.
export function encounterRez(from: 'root' | 'remote', useful: (g: Game, ice: Piece) => boolean,
  extra?: Definition['smartRez']): Pick<Definition, 'smartRez' | 'rezBluff'> {
  return {
    rezBluff: { atIce: { from, useful } },
    smartRez: ctx => {
      const { game, source, window } = ctx
      const ice = game.run?.ice
      return !!extra?.(ctx) || (window === 'approach-ice' && !!ice &&
        (from === 'remote' || attacks(game, source)) && useful(game, ice))
    },
  }
}

// Last rez window before passing all ice, including an unprotected server.
export const passAllRez = encounterRez('root', g => g.run?.position === 1,
  ({ game, source, window }) => window === 'initiation' && attacks(game, source) && !game.run!.position)

export function beforeDraw({ game, window }: SmartContext) {
  return game.active === 'corp' && window === 'start-window'
}

export function threatened({ game, window, source }: SmartContext) {
  return window === 'approach-server' && accessRoots(game).some(s => s.id === source.server)
}

// These replacements still expose or move cards on top of R&D or in HQ.
// A draw or shuffle before success can defend them without a normal breach.
export function threatenedPiles(g: Game) {
  const occupied = (id: string) =>
    (id === 'rd' && g.corp.deck.length) || (id === 'hq' && g.corp.hand.length) ||
    (id === 'archives' && g.corp.discard.length)
  const piles = breachServers(g).filter(occupied)
  const r = g.run
  const replacement = r?.source && registry[r.source.id].breachPreview
  if (r && replacement?.from === r.server &&
      ((replacement.revealsPile && occupied(r.server)) || (replacement.single === r.server && mayAccess(g))))
    piles.push(r.server)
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

// A defense can check both costs at approach, before access. A visible
// shortfall can make a normally unrelated draw or cash-out urgent.
export function approachShortfall({ game, window }: SmartContext, cost: 'cards' | 'credits') {
  if (window !== 'approach-server') return false
  const available = cost === 'cards' ? game.corp.hand.length : game.money('corp')
  const servers = approachServers(game)
  return game.activeCards('corp').some(t =>
    !!t.server && servers.includes(t.server) && (registry[t.id].approachCost?.[cost] ?? 0) > available)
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
