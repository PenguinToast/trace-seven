import type { Side } from '../types.ts'
import type { Decision, Game, Option, Piece } from './api.ts'
import type { Policy, Stop } from './timing.ts'
import { sourcePiece } from './api.ts'
import { semanticIds } from './choices.ts'
import { def } from './pieces.ts'

const facedown = (p: Piece) => !p.rezzed && !p.faceup

// These decisions depend only on the public board. Even a facedown card
// the Corp can't rez gets a stop, so a pause doesn't give away its identity.
function boardStop(g: Game, side: Side, window: Stop) {
  const r = g.run
  if (side === 'runner') return window === 'encounter-ice' && !!r?.subs.some((s) => !s.broken && !s.fired)
  if (window === 'approach-ice') return !!r?.ice && !r.ice.rezzed
  if (window === 'start-window' && g.active === 'corp') return g.servers.some((s) => s.root.some(facedown))
  if (window === 'approach-server') return g.servers.some((s) => s.id === r?.server && s.root.some(facedown))
  return false
}

export function priorityStop(
  g: Game,
  side: Side,
  mode: Policy,
  window: Stop,
  options: Option[],
  displaced: boolean,
): Decision['pause'] {
  if (mode === 'always') return { reason: 'always' }
  if (mode === 'pass') return
  if (mode === 'able') return options.length ? { reason: 'able' } : undefined
  if (!displaced && boardStop(g, side, window)) return { reason: 'board' }
  const option = options.find(a => smartStop(g, side, a, displaced ? 'movement' : window))
  if (option) return { reason: 'ability', option }
}

export function recordRunPass(game: Game, window: Stop, options: Option[]) {
  for (const option of options) {
    const source = option[sourcePiece]
    if (source && option.kind !== 'rez') def(source).onSmartPass?.({ game, source, window, option })
  }
}

// Only decide whether to pause. Every legal ability is still available
// in a window opened by another card, a public decision, or Hold.
function smartStop(game: Game, side: Side, option: Option, window: Stop) {
  if (option.secondary) return false
  if (option.dynamic !== 'pump' && window === 'response' && side === game.active) return true
  const source = option[sourcePiece]
  const hook = source && (option.kind === 'rez' ? def(source).smartRez : def(source).smartStop)
  if (hook) return hook({ game, source, window, option })
  // Unresolved subroutines already guarantee an encounter stop.
  return option.kind !== 'rez' && option.dynamic !== 'pump'
}

// Smart play remembers an inactive player's pass between clicks only
// until their paid menu changes, they hold priority, or the turn ends.
export function responseKey(g: Game, side: Side, options: Option[]) {
  const useful = options.filter((a) => smartStop(g, side, a, 'response'))
  return useful.length
    ? JSON.stringify([g.serial, semanticIds({ side, phase: 'response', options: useful }).sort()])
    : ''
}
