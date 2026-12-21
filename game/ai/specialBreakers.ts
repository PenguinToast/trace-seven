import { baseDesign } from '../reboot.ts'
import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import type { Face, Server, View } from '../types.ts'
import { counters, spec, visitRig } from './shared.ts'

export const heapBreakers = new Set(['paperclip', 'black_orchestra', 'mkultra'])
export const disposableBypass = new Set(['abagnale', 'demara', 'lustig'])
const dogs = new Set(['cerberus_lady_h1', 'cerberus_cuj_0_h3', 'cerberus_rex_h2'])
const singleEncounter = new Set(['faerie', 'mongoose', 'deus_x', 'sharpshooter', 'spike', 'shiv', 'crowbar'])

export const unusedMemory = (v: View, id: string) =>
  Math.max(0, (v.runner.maxMemory ?? 4) - (v.runner.memory ?? 0) - (cards[id].memory ?? 0))

// Harbinger survives its first trash facedown. The Corp can count
// unidentified installs as fodder without learning their printed faces.
export const hungerFood = (v: View) => v.rig.reduce((n, f) =>
  n + (!f.id || f.facedown ? 1 : cardHints[f.id]?.survivesTrash && !f.suppressed ? 2 : 0), 0)

// Number of payments still available from this copy. A hypothetical
// installation has printed strength and no counters yet.
export function limitedUses(v: View, b: Face) {
  const id = baseDesign(b.id!), fresh = b.strength === undefined
  if (cardHints[b.id!]?.virus?.sharedBreak) {
    let amount = 0
    visitRig(v, t => { amount += counters(t, 'virus') })
    return amount
  }
  const extra = cardHints[b.id!]?.powerBreakTypes
  if (extra) return fresh ? extra.initial : counters(b, 'power')
  if (dogs.has(id)) return fresh ? 4 : counters(b, 'power')
  if (id === 'endless_hunger') return hungerFood(v)
  if (id === 'overmind') return fresh ? unusedMemory(v, b.id!) : counters(b, 'power')
  if (id === 'mammon') return counters(b, 'power')
  if (id === 'god_of_war') return counters(b, 'virus')
  if (id === 'crypsis') return counters(b, 'virus') + 1
  if (singleEncounter.has(id)) return 1
  if (id === 'faust') return v.runner.hand.length
}

// Mirror the payment when the next decision may inspect the physical
// rig. An encounter limit alone does not imply the breaker is trashed.
export function limitedPayment(f: Face): 'virus' | 'power' | 'trash' | undefined {
  const id = baseDesign(f.id!)
  if (cardHints[f.id!]?.powerBreakTypes || dogs.has(id) || id === 'overmind' || id === 'mammon') return 'power'
  if (id === 'god_of_war' || id === 'crypsis' && counters(f, 'virus')) return 'virus'
  if (id === 'crypsis' || singleEncounter.has(id) && id !== 'mongoose') return 'trash'
}

export function usesNeeded(design: string, rows: number, gap: number) {
  const id = baseDesign(design)
  if (cardHints[design]?.virus?.sharedBreak) return rows + gap
  if (dogs.has(id)) return Math.ceil(rows / 2)
  if (id === 'crypsis' || singleEncounter.has(id)) return 1
  return id === 'faust' ? rows + Math.ceil(gap / 2) * (design === 'reboot_faust' ? 3 : 1) : rows
}

const stealthClass: Record<string, string> = {
  lockpick: 'decoder', silencer: 'killer', dyson_fractal_generator: 'fracter',
}
export function stealth(v: View, b: Face) {
  let available = 0
  visitRig(v, f => {
    const required = stealthClass[baseDesign(f.id!)]
    if (required && !spec(b)?.subtypes.includes(required)) return
    if (!f.suppressed && !f.facedown && spec(f)?.subtypes.includes('stealth'))
      available += counters(f, 'credit') + counters(f, 'recurring')
  })
  return available
}

export function localBreakCost(s?: Server) {
  let cost = 0
  if (s) for (const f of s.root) if (f.rezzed && !f.suppressed) cost += cardHints[f.id!]?.localBreakCost ?? 0
  return cost
}

// A live quote includes run effects such as Interrupt 0. Elsewhere the
// visible server upgrades are all we can price. X is separate from tax.
function combinedCost(v: View, b: Face, minimum: number, s?: Server) {
  const ice = v.run?.ice
  if (ice && v.run?.server === s?.id) {
    const quote = v.actions.find(a => a.card === b.uid && a.encounterBreak === ice && a.creditCost != null)
    if (quote?.creditCost != null) return quote.creditCost
    const amount = v.actions[0]
    if (minimum === 1 && v.focus?.uid === b.uid && typeof amount?.mode === 'number' && !v.funding)
      return minimum + (amount.amountOffer?.pay ?? amount.mode) - amount.mode
  }
  return minimum + localBreakCost(s)
}

// Prices for abilities that combine pumping and breaking or use a
// different currency. Return undefined for ordinary printed rates.
export function specialCost(v: View, b: Face, rows: number, gap: number, s?: Server) {
  const id = baseDesign(b.id!)
  const limit = limitedUses(v, b)
  if (limit !== undefined && usesNeeded(b.id!, rows, gap) > limit) return Infinity
  if (cardHints[b.id!]?.virus?.sharedBreak) return 0
  if (dogs.has(id)) return gap
  switch (id) {
    case 'paperclip': return Math.max(rows, gap) + combinedCost(v, b, 1, s) - 1
    case 'black_orchestra':
    case 'mkultra': return combinedCost(v, b, 3, s) * (Math.max(0, Math.ceil(gap / 2) - 1) + Math.ceil(rows / 2))
    case 'overmind': return gap
    case 'god_of_war': return 2 * gap
    case 'mammon': return 2 * Math.ceil(gap / 2)
    case 'faust': return 0
    case 'chameleon': return gap ? Infinity : rows
    case 'study_guide': return 2 * gap + rows
    case 'sharpshooter': return Math.ceil(gap / 2)
    case 'deus_x': return gap ? Infinity : 0
    case 'crowbar':
    case 'spike':
    case 'shiv': return gap || rows > 3 ? Infinity : 0
    case 'flashbang': return gap + 6
    case 'blackat': return gap * 2 + rows
    case 'switchblade': return stealth(v, b) >= 1 + Math.ceil(gap / 7) ? 1 + Math.ceil(gap / 7) : Infinity
    case 'dai_v': return stealth(v, b) >= 2 ? gap + 2 : Infinity
    case 'fawkes': return gap && !stealth(v, b) ? Infinity : gap + rows
    case 'blackstone':
    case 'houdini':
    case 'dagger':
    case 'refractor': {
      const pumps = Math.ceil(gap / (id === 'dagger' ? 5 : id === 'refractor' ? 3 : 4))
      if (pumps && stealth(v, b) < pumps) return Infinity
      return rows + pumps * (id === 'blackstone' ? 3 : id === 'houdini' ? 2 : 1)
    }
  }
}
