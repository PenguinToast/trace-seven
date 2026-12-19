import { createHmac } from 'node:crypto'
import type { View } from './types.ts'

// Server and offline callers keep the deal seed. Give the pilot only
// one private sample, independent of handles and the engine's random
// stream. A decision number counts actions or psi games within the
// active player's turn. Priority and payment prompts do not advance it.
export function policyRoll(seed: string, v: View, decisionNumber: number, salt = '') {
  if (!v.psiBid && (v.phase !== 'action' || v.run || v.active !== v.side)) return
  const key = ['policy', salt, v.turn, v.active, v.side, v.psiBid?.id ?? 'action', decisionNumber]
  return createHmac('sha256', seed).update(JSON.stringify(key)).digest().readUInt32LE(0) / 2 ** 32
}
