import type { Card } from '../catalog.ts'
import type { SubEffect } from '../types.ts'
import type { Definition, Effect, Value } from './api.ts'

// Other effects can end a run and do more than their estimate describes.
export const plainStop: SubEffect = Object.freeze({ end: 'run' })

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
    const creditLoss = (result?.creditLoss ?? 0) + (subEffect.creditLoss ?? 0)
    result = { ...result, ...subEffect, ...(damage ? { damage } : {}), ...(creditLoss ? { creditLoss } : {}) }
  }
  if (result?.safeToFire && !effects.every(fx => fx.subEffect?.safeToFire)) {
    const { safeToFire, ...rest } = result
    return rest
  }
  return result
}

type PrintedCap = Exclude<Definition['maxPrintedBreak'], Value>
// Position-only limits are public. Source-dependent limits still need
// the live encounter and stay out of the preview.
export function printedCap(rule: PrintedCap, server?: string, advancement = 0) {
  if (!rule || (rule.server && rule.server !== server) || advancement < (rule.advancement ?? 0)) return Infinity
  return rule.limit
}

type IcePreview = { subs: SubEffect[]; clicks?: number; credits?: number; batch?: number; restriction?: Definition['iceBreakRestriction']; noAI?: true; noBypass?: true; suppressHosted?: true; cannotLower?: true; copySubtype?: string; onRez?: true; printedCap?: PrintedCap; encounterLoss?: number }
type Rates = { target?: NonNullable<Definition['breaker']>['target']; cost?: number; batch?: number; boost?: number; fee?: number }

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
        printedCap: typeof d.maxPrintedBreak === 'object' ? d.maxPrintedBreak : undefined,
        encounterLoss: d.encounter?.subEffect?.creditLoss,
        ...(d.noAIBreak && { noAI: true }),
        ...(d.noBypass && { noBypass: true }),
        ...(d.suppressHosted && { suppressHosted: true }),
        ...(d.copySubtype && { copySubtype: d.copySubtype }),
        ...(d.cannotLower && { cannotLower: true }),
        ...(d.rez && { onRez: true }),
        batch: d.iceBreakCount, restriction: d.iceBreakRestriction,
        clicks: d.iceBreakCost && d.iceBreakCost < 0 ? -d.iceBreakCost : undefined,
        credits: d.iceBreakCost !== undefined && d.iceBreakCost >= 0 ? d.iceBreakCost : undefined,
      }
    }
    const b = d.breaker
    if (b) breakerRates[id] = { cost: fixed(b.breakCost), batch: b.breaks, target: b.target, boost: fixed(b.pump), fee: fixed(b.pumpCost) }
  }
  return { icePreview, breakerRates }
}
