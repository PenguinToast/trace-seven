import { baseDesign } from '../reboot.ts'
import { cards } from '../catalog.ts'
import { cardHints, icePreview } from '../registry.ts'
import type { Face, View } from '../types.ts'
import { counters, fracterOnly, iceBlank, spec, visitRig } from './shared.ts'

// Lesson tips need breaker compatibility without loading the hint strategy.
const types: Record<string, string> = { fracter: 'barrier', killer: 'sentry', decoder: 'code gate', ai: 'ai' }
export const classes: Record<string, string> = Object.create(null)
for (const q of Object.values(cards)) {
  if (!q.subtypes.includes('icebreaker')) continue
  classes[q.id] = types[q.subtypes.find((t) => types[t]) || ''] || 'ai'
}
export const coreIce = ['barrier', 'sentry', 'code gate']
export function iceTypes(ice: Face) {
  // Live encounters carry current types. Between runs a hosted
  // Chromatophores still opens this route to all three breaker classes.
  return ice.iceTypes ?? (ice.hosted?.some(f => f.id === 'chromatophores') ? coreIce : spec(ice)?.subtypes ?? [])
}

export function supports(id: string, ice: Face) {
  if (fracterOnly(ice) && classes[id] !== 'barrier') return false
  const sub = iceTypes(ice)
  if (!iceBlank(ice) && (icePreview[ice.id!]?.noAI || ice.id === 'hortum' && counters(ice) >= 3) &&
      cards[id]?.subtypes.includes('ai')) return false
  if (cardHints[id]?.powerBreakTypes?.types.some(t => spec(ice)?.subtypes.includes(t))) return true
  const types = cardHints[id]?.declaredIceTypes
  if (types) return types.some(t => sub.includes(t))
  switch (baseDesign(id)) {
    // Encounter faces enumerate only the three core subtypes. Other
    // interfaces still use the public print.
    case 'gingerbread': return !!spec(ice)?.subtypes.includes('tracer')
    case 'deus_x': return !!spec(ice)?.subtypes.includes('ap')
    case 'sharpshooter': return !!spec(ice)?.subtypes.includes('destroyer')
    case 'aghora': return (spec(ice)?.cost ?? 0) >= 5
    case 'sadyojata': return sub.filter(t => coreIce.includes(t)).length +
      (spec(ice)?.subtypes.filter(t => !coreIce.includes(t)).length ?? 0) >= 3
    case 'vamadeva': return (ice.subs?.length ?? icePreview[ice.id!]?.subs.length) === 1
    case 'savant': return sub.includes('code gate') || sub.includes('sentry')
    case 'adept': return sub.includes('barrier') || sub.includes('sentry')
    case 'sage': return sub.includes('barrier') || sub.includes('code gate')
    case 'laamb':
    case 'engolo': return true
  }
  return (
    classes[id] === 'ai' ||
    sub.includes(classes[id]) ||
    (['lobisomem', 'penrose'].includes(id) && sub.includes('barrier'))
  )
}
export function activeBreakers(v: View) {
  const tools: Face[] = []
  visitRig(v, f => {
    if (!f.facedown && !f.suppressed && classes[f.id!]) tools.push(f)
  })
  return tools
}
