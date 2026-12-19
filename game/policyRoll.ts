import { createHmac } from 'node:crypto'
import type { View } from './types.ts'

// Server and offline callers keep the deal seed. Give the pilot only
// one private sample, independent of handles and the engine's random
// stream. A rewind restores the logical decision number. Neither the
// recording revision nor the published menu keys have that guarantee.
export function policyRoll(seed: string, v: View, decisionNumber: number, salt = '') {
  if (!v.psiBid && (v.phase !== 'action' || v.run || v.active !== v.side)) return
  const key = ['policy', salt, v.side, decisionNumber, v.psiBid?.id ?? 'action']
  return createHmac('sha256', seed).update(JSON.stringify(key)).digest().readUInt32LE(0) / 2 ** 32
}
