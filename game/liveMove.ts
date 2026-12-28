import { runIce } from './decisionLabels.ts'
import { rowIds } from './engine/breakPlan.ts'
import { InvalidPick } from './engine/errors.ts'
import qualifiers from './data/moveQualifiers.json' with { type: 'json' }
import type { Brief } from './protocol.ts'
import type { MovePlan, RowId, View } from './types.ts'

type Encounter = Pick<View, 'run' | 'servers'>

// Bind a draft to the exact ordered rows its prices were computed against.
// A grant can change them without changing the underlying ice or its text.
export function encounterRows(view: Encounter) {
  const ice = runIce(view)
  if (ice?.subs) return [ice.uid, ...ice.subs.map(row => row.rowId)]
}

// A draft belongs to the menu the seat can actually use. Offer order and
// grip layout may change on refresh. Row order matters for indexed picks.
export function decisionId(
  brief: Pick<Brief, 'id' | 'branch' | 'revision'>,
  view: View,
  actions = view.actions,
  mode: 'ordinary' | 'prepared' | 'response' | 'lesson' | 'practice' | 'review' = 'ordinary',
) {
  return JSON.stringify([
    brief.id, brief.branch, brief.revision, view.side, view.decision, mode,
    actions.map(a => a.key).sort(), encounterRows(view),
    actions.some(a => a.gripPump) ? view.runner.hand.map(f => f.uid).sort() : undefined,
  ])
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

// Both RPCs bind the rows on the board where the player chose them.
// Only portable puzzle scripts and the display draft use positions.
function bind(view: Encounter, plan: MovePlan): MovePlan<RowId> {
  if (plan.breakPlan) {
    const { ice, subs } = plan.breakPlan
    return { breakPlan: { ice, subs: targets(view, ice, subs) } }
  }
  if (plan.gripBreak) {
    const { gripBreak } = plan
    const subs = gripBreak.ice === undefined && !gripBreak.subs.length
      ? [] : targets(view, gripBreak.ice, gripBreak.subs)
    return { gripBreak: { ...gripBreak, subs } }
  }
  return plan
}

// Untyped callers must not silently lose a qualifier or have one plan
// win over another. An empty installation selection still commits.
function qualifier(plan: MovePlan) {
  const fields = Object.keys(plan) as (keyof MovePlan)[]
  if (!fields.length) return ''
  const field = fields[0]
  if (fields.length !== 1 || !Object.hasOwn(qualifiers, field) || plan[field] == null)
    throw new InvalidPick('Invalid card selection')
  return qualifiers[field]
}

// The ordinary move envelope needs a reserved prefix so that an older
// peer cannot execute an unsupported selection as a plain click.
export function boardMove(view: Encounter, key: string, plan: MovePlan = {}): MovePlan<RowId> & { key: string } {
  const prefix = qualifier(plan)
  return { ...bind(view, plan), key: prefix ? prefix + '/' + key : key }
}

// Puzzle authoring sends the offer key separately from its selection.
export function authorMove(view: Encounter, key: string, plan: MovePlan = {}) {
  qualifier(plan)
  return { key, plan: bind(view, plan) }
}
