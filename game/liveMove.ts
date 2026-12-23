import { runIce } from './decisionLabels.ts'
import { rowIds } from './engine/breakPlan.ts'
import { InvalidPick } from './engine/errors.ts'
import { boardMoveKey, type BoardPlan } from './protocol.ts'
import type { RowId, View } from './types.ts'

type Encounter = Pick<View, 'run' | 'servers'>

// Bind a draft to the exact ordered rows its prices were computed against.
// A grant can change them without changing the underlying ice or its text.
export function encounterRows(view: Encounter) {
  const ice = runIce(view)
  if (ice?.subs) return [ice.uid, ...ice.subs.map(row => row.rowId)]
}

function targets(view: Encounter, ice: string | undefined, indices: number[]): RowId[] {
  const rows = ice && ice === view.run?.ice ? runIce(view)?.subs : undefined
  const ids = rowIds(rows)
  if (!rows || !ids || !indices.length || new Set(indices).size !== indices.length)
    throw new InvalidPick('Invalid selection of subroutines')
  return Array.from(indices, i => {
    const row = rows[i]
    if (!Number.isSafeInteger(i) || !row || row.broken || row.fired)
      throw new InvalidPick('Invalid selection of subroutines')
    return ids[i]
  })
}

// The live wire has no positional fallback. Keep the original board plan
// numeric for local puzzle authoring and playback of historical decisions.
export function boardMove(view: Encounter, key: string, plan: BoardPlan = {}): BoardPlan<RowId> & { key: string } {
  const { breakPlan, gripBreak, ...rest } = plan
  const move: BoardPlan<RowId> & { key: string } = { ...rest, key: boardMoveKey(key, plan) }
  if (breakPlan) move.breakPlan = { ...breakPlan, subs: targets(view, breakPlan.ice, breakPlan.subs) }
  if (gripBreak) {
    const subs = gripBreak.ice === undefined && !gripBreak.subs.length
      ? [] : targets(view, gripBreak.ice, gripBreak.subs)
    move.gripBreak = { ...gripBreak, subs }
  }
  return move
}
