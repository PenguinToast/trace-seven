import { createHmac } from 'node:crypto'
import type { View } from './types.ts'

// Server and offline callers keep the deal seed. Give the pilot only
// one private sample, independent of handles and the engine's random
// stream. Rewinding restores the visible event count on this branch.
export function policyRoll(seed: string, v: View, salt = '') {
  if (!v.psiBid && (v.phase !== 'action' || v.run || v.active !== v.side)) return
  const key = ['policy', salt, v.side, v.turn, v.eventCount ?? v.logCount, v.phase, v.corp.clicks, v.runner.clicks, v.psiBid?.id]
  return createHmac('sha256', seed).update(key.join('/')).digest().readUInt32LE(0) / 2 ** 32
}
