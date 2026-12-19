import { minAmountChoices } from '../../amounts.ts'
import type { Game, Piece } from '../../api.ts'
import { interfaceReason } from '../../breakRequirements.ts'
import { def } from '../../pieces.ts'
import { publicCard } from '../../projection.ts'
import { defenses } from './ice.ts'

const deniesAI = (g: Game, ice: Piece) => def(ice).noAIBreak || def(ice).denyAI?.(g, ice)

// Raise strength just past as many compatible, faceup breakers as possible.
// Avoid landing on the strength of an exact-strength breaker.
// This uses current strength, without guessing at future pumps or grip cards.
export function iceBoostAmount(g: Game, ice: Piece, max: number, fallback: number) {
  if (max + 1 < minAmountChoices) return
  const base = g.strength(ice)
  const steps = [Math.min(max, fallback), 0]
  const exact = new Set<number>()
  for (const p of g.rig) {
    if (!publicCard(p) || !g.subtype(p, 'icebreaker')) continue
    if (g.subtype(p, 'ai') && deniesAI(g, ice)) continue
    const { breaker, alternateBreak } = def(p)
    if (breaker?.target === 'equal') {
      exact.add(g.strength(p) - base)
      continue
    }
    const usable = breaker && !interfaceReason(g, p, ice, breaker) ||
      alternateBreak?.enabled(g, p) && !interfaceReason(g, p, ice, alternateBreak)
    if (!usable) continue
    const n = (breaker?.target === 'zero' ? 0 : g.strength(p)) - base + 1
    if (n > 0 && n <= max) steps.push(n)
  }
  for (let n of steps.sort((a, b) => b - a)) {
    while (exact.has(n)) n++
    if (n <= max) return n
  }
  return steps[0]
}

// Mammon loses its unspent counters this turn. Cover the largest single
// rezzed ice it can clear while reserving 2₡ for each +2 strength boost.
export function mammonAmount(g: Game, p: Piece, max: number) {
  if (max + 1 < minAmountChoices) return
  const base = g.strength(p)
  let best = 0
  for (const ice of defenses(g)) {
    if (!ice.rezzed || deniesAI(g, ice)) continue
    const pumps = Math.max(0, Math.ceil((g.strength(ice) - base) / 2))
    if (max - 2 * pumps <= best) continue
    const buy = g.subs(ice).length - (p.counters.power ?? 0)
    if (buy > best && buy + 2 * pumps <= max) best = buy
  }
  return best
}
