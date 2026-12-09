import { createHash } from 'node:crypto'
import { cards } from '../catalog.ts'
import { stableJSON } from '../stableJSON.ts'
import type { Side } from '../types.ts'
import { sourcePiece, type Game, type Option } from './api.ts'
import { pricedChoice } from './choices.ts'
import { def } from './pieces.ts'
import { newlyFundedDamage } from './damageThreats.ts'

export type TurnPasses = Partial<Record<Side, Partial<Record<Side, string>>>>

export function forgetTurn(key: string) {
  if (key === 'forget-turn/corp') return 'corp'
  if (key === 'forget-turn/runner') return 'runner'
}

// A facedown agenda has to get the same new offer as a newly affordable
// asset. Saturate at the highest public root price, never the actual one.
const rootPrice = Math.max(...Object.values(cards)
  .filter(c => c.type === 'asset' || c.type === 'upgrade').map(c => c.cost ?? 0))

// This is a quote for the *first* paid opportunity, before refills, triggers
// and the mandatory draw. Only the private game state stores the fingerprint.
export function turnPassQuote(g: Game, side: Side, options: Option[], stackChanges: number, stringify = stableJSON) {
  const decision = { side, phase: 'start-window', window: 'start-window' as const, options }
  const menu = options.flatMap(o => {
    // Score and rez can be absent from a legal menu for private reasons.
    // Their public slots and possible payment changes are compared below.
    if (o.kind === 'continue' || o.kind === 'rez' || o.kind === 'score' || o.secondary) return []
    const p = o[sourcePiece]
    const d = p && def(p)
    const install = d?.responseInstall
    const choices = p && typeof install === 'function' ? install(g, p) : undefined
    return [stringify([
      pricedChoice(decision, o), p?.marks.used, p?.counters,
      p && d?.smartStop?.({ game: g, source: p, window: 'start-window', option: o }),
      choices?.targets.map(t => t.uid).sort(), !!choices?.costWaived,
      install === 'top' ? stackChanges : install === 'search' ? g.runner.deck.length : undefined,
      p && d?.emergencyGain?.(g, p),
    ])]
  }).sort()
  const roots = g.servers.flatMap(s => s.root.map(p => [
    s.id, p.uid, p.installed, p.rezzed, p.faceup, p.counters.advancement,
    p.marks.noScoreRez === g.serial, p.marks.noScore === g.serial,
  ]))
  const blind = g.servers.some(s => s.root.some(p => !p.rezzed && !p.faceup))
  const active = g.activeCards()
  const threats = active.flatMap(p => {
    const d = def(p)
    if (!d.on?.turnStart && !d.on?.beforeDraw && !d.mod?.rezCost && !d.creditFor && !d.fundsRez &&
        !d.purgeBefore?.['start-window'] && !d.chargeBefore && !d.threatensTurnStartDamage &&
        !d.readsStackAtTurnStart && !d.demandsRunnerClicks && !d.installCostResets) return []
    return [[p.uid, p.counters, d.threatensTurnStartDamage?.(g, p), d.chargeBefore?.(g, p, 'start-window'),
      d.installCostResets && [p.marks.used, d.installCostResets(g, p)],
      d.purgeBefore?.['start-window']?.(g, p), d.readsStackAtTurnStart?.(g, p), d.demandsRunnerClicks?.(g, p)]]
  })
  // A fresh heap target can matter before the first draw, even when the
  // button that puts it on top of the stack still looks identical.
  const stackDraw = side === 'runner' && g.active === 'runner' &&
    active.some(p => def(p).readsStackAtTurnStart?.(g, p))
  return createHash('sha256').update(stringify([
    g.active, side, menu, roots, threats, g[g.active].clicks, g.corp.points, g.runner.points,
    g.runner.tags, g.runner.core, g.runner.hand.length, !!g.runner.deck.length,
    stackDraw && [stackChanges, g.runner.discard.map(p => p.uid).sort()],
    g.active === 'corp' && [Math.min(2, g.corp.deck.length), newlyFundedDamage(g, -1, true)],
    blind && [Math.min(rootPrice, g.corp.credits), g.corp.badPub, g.corp.hand.length >= 3,
      g.corp.scored.some(p => !p.marks.noForfeit), g.installed('corp').length > 1],
  ])).digest('base64url')
}
