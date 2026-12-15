import type { Game, Piece } from './api.ts'
import { msg } from './messages.ts'

export const noBreak = () => msg('Breaking is prevented.')
export const needHostIce = (g: Game, p: Piece) =>
  g.run?.ice === p.host ? undefined : msg('Only on the ice hosting this card.')

export function needIce(g: Game, phase: string) {
  if (phase !== 'encounter-ice' || !g.run?.ice) return msg('Only while encountering ice.')
}

export function needIceType(g: Game, type: string) {
  if (type && type !== 'all' && !g.subtype(g.run!.ice!, type)) return msg('Wrong ice subtype.')
}

export function needStrength(g: Game, p: Piece) {
  const required = g.strength(g.run!.ice!)
  if (required > g.strength(p)) return msg('Requires strength {0}.', required)
}

// Common to a manual interface, a planned break and non-breaker tools.
// The encounter menu already knows the remaining count and per-copy limit.
export function breakRestriction(g: Game, p: Piece, left?: number, max?: number) {
  const { ice, subs, flags } = g.run!
  if (!(left ?? subs.some(s => !s.broken && !s.fired))) return msg('No subroutines left to break.')
  if (flags['noBreak' + p.uid] || g.mod('preventBreak', ice!) || (max ?? g.breakLimit(ice!, p)) <= 0)
    return noBreak()
}
