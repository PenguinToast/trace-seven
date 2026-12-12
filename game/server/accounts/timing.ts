import type { Client } from 'pg'
import { parseStop, type Policies, type Policy, type TimingChoice } from '../../engine/timing.ts'
import type { Side } from '../../types.ts'
import { check, isRecord } from '../validation.ts'

// Each side has a flat map so simultaneous edits in different matches can
// replace one setting without copying another seat's or match's defaults.
export async function readTiming(db: Client, owner: string, side: Side) {
  const { rows } = await db.query('SELECT timing_defaults -> $2::text AS settings FROM accounts WHERE owner=$1', [owner, side])
  const settings = rows[0]?.settings
  if (!isRecord(settings)) return
  const stops: Policies = {}
  for (const [name, mode] of Object.entries(settings)) {
    // A previous or future version may support different windows or modes.
    const stop = typeof mode === 'string' && parseStop(`stop/${name}/${mode}`, side)
    if (stop && stop.mode !== 'smart') stops[stop.name] = stop.mode
  }
  const manualWindows = settings.manualWindows === true
  if (manualWindows || Object.keys(stops).length) return { manualWindows, stops }
}

type Change = { manualWindows: boolean } | { name: TimingChoice; mode: Policy }

// In the match transaction, merge only the setting the player just changed.
// The profile version and its independent browser save remain untouched.
export async function saveTiming(db: Client, owner: string, side: Side, change: Change) {
  check('manualWindows' in change ? typeof change.manualWindows === 'boolean'
    : parseStop(`stop/${change.name}/${change.mode}`, side))
  const patch = 'manualWindows' in change ? { manualWindows: change.manualWindows } : { [change.name]: change.mode }
  await db.query(`
    UPDATE accounts SET timing_defaults = jsonb_set(coalesce(timing_defaults, '{}'), ARRAY[$2::text],
      coalesce(timing_defaults -> $2::text, '{}') || $3::jsonb)
    WHERE owner=$1`, [owner, side, JSON.stringify(patch)])
}
