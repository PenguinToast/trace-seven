import { cardHints } from '../../registry.ts'
import type { Face, View } from '../../types.ts'
import { spec } from '../shared.ts'

// Leaving play discards old counters and modifiers. Count only the
// install triggers here. Growth at later turn starts is a separate step.
export function freshProgram(f: Face, v?: View): Face {
  const h = cardHints[f.id!]
  const power = h?.initialCounters?.power ?? h?.powerBreakTypes?.initial
  let virus = h?.initialCounters?.virus ?? 0
  if (v && spec(f).subtypes.includes('virus')) for (const t of v.rig)
    if (!t.suppressed && !t.facedown) virus += cardHints[t.id!]?.virusInstallBonus ?? 0
  const installed: Face = { id: f.id, uid: f.uid, installedThisTurn: true }
  if (power || virus) installed.counters = { power: power ?? 0, virus }
  return installed
}
