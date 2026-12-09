import type { Card } from '../catalog.ts'
import type { SubEffect } from '../types.ts'
import type { Definition, Effect, Value } from './api.ts'

// Attach only public possibilities to a new effect. Never evaluate a
// condition, consume randomness or peek at hidden state for a preview.
export function risk(subEffect: SubEffect | undefined, effect: Effect): Effect {
  if (subEffect) effect.subEffect = Object.freeze(subEffect)
  return effect
}

export function conditional(fx: Effect, end: 'conditional' | 'unless') {
  const outcome = fx.subEffect
  return outcome?.end ? { ...outcome, end } : outcome
}

export function combined(effects: Effect[]) {
  let result: SubEffect | undefined
  for (const { subEffect } of effects) {
    if (!subEffect) continue
    const damage = (result?.damage ?? 0) + (subEffect.damage ?? 0)
    result = { ...result, ...subEffect, ...(damage ? { damage } : {}) }
  }
  return result
}

type IcePreview = { subs: SubEffect[]; clicks?: number; onRez?: true }
type Rates = { cost?: number; batch?: number; boost?: number; fee?: number }

const fixed = (rate: number | Value) => typeof rate === 'number' ? rate : undefined

// This data also goes to browser hints. Export no code, private rule
// values, or state. Variable costs need an estimate from the seat's view.
export function encounterData(cards: Record<string, Card>, definitions: Record<string, Definition>) {
  const icePreview: Record<string, IcePreview> = Object.create(null)
  const breakerRates: Record<string, Rates> = Object.create(null)
  for (const [id, d] of Object.entries(definitions)) {
    if (cards[id].type === 'ice') {
      const effects = d.previewSubs ?? d.subs ?? []
      if (!Array.isArray(effects)) throw Error('Variable ice needs previewSubs: ' + id)
      icePreview[id] = {
        subs: effects.map(fx => fx.subEffect ?? {}),
        ...(d.rez && { onRez: true }),
        clicks: d.iceBreakCost && d.iceBreakCost < 0 ? -d.iceBreakCost : undefined,
      }
    }
    const b = d.breaker
    if (b) breakerRates[id] = { cost: fixed(b.breakCost), batch: fixed(b.breaks), boost: fixed(b.pump), fee: fixed(b.pumpCost) }
  }
  return { icePreview, breakerRates }
}
