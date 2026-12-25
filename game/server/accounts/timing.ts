import type { Client } from 'pg'
import { parseStop, type Policy, type TimingChoice } from '../../engine/timing.ts'
import type { Side } from '../../types.ts'
import { check } from '../validation.ts'

type Change = { manualWindows: boolean } | { name: TimingChoice; mode: Policy }

// Match the native account settings used by the socket benchmarks and resume checks.
export async function saveTiming(db: Client, owner: string, side: Side, change: Change) {
  check('manualWindows' in change ? typeof change.manualWindows === 'boolean'
    : parseStop(`stop/${change.name}/${change.mode}`, side))
  const patch = 'manualWindows' in change ? { manualWindows: change.manualWindows } : { [change.name]: change.mode }
  await db.query(`
    UPDATE accounts SET timing_defaults = jsonb_set(coalesce(timing_defaults, '{}'), ARRAY[$2::text],
      coalesce(timing_defaults -> $2::text, '{}') || $3::jsonb)
    WHERE owner=$1`, [owner, side, JSON.stringify(patch)])
}
