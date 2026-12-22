import { runIce } from '../../decisionLabels.ts'
import type { View } from '../../types.ts'

type Board = Pick<View, 'run' | 'servers'>

// Ice is stored from the root out on both seats. The encountered copy
// can be elsewhere (even behind the marker or in an access portrait).
function awayFromRail(v: Board) {
  const r = v.run
  if (r?.phase !== 'encounter-ice' || !r.traversal || !r.ice) return
  const site = v.servers.find(s => s.id === r.server)
  if (!site || (!r.traversal.reached && site.ice[r.traversal.iceAhead - 1]?.uid === r.ice)) return
  const ice = runIce(v)
  if (ice?.id && ice.rezzed && !ice.facedown) return ice.uid
}

export type EncounterBranch = { direction: 'out' | 'back'; ice?: string }

// Never infer movement from a title, a moved card or a standalone
// encounter. A second off-rail encounter gets its own outward signal.
export function encounterBranch(before: Board, view: Board): EncounterBranch | undefined {
  const from = before.run, to = view.run
  if (!from?.traversal || !to?.traversal || from.server !== to.server || to.phase === 'run-end' ||
      (from.phase === to.phase && from.ice === to.ice)) return
  const ice = awayFromRail(view)
  if (ice) return { direction: 'out', ice }
  const old = awayFromRail(before)
  if (!old || (to.phase === 'encounter-ice' && !runIce(view)?.rezzed)) return
  // An access portrait disappears on resumption. Pulse the marker
  // alone instead of following the card back into a hidden pile.
  const source = runIce(view, old)
  return { direction: 'back', ice: source?.id && source.rezzed && !source.facedown ? old : undefined }
}

// Slot edges stay stable when a card rotates, rises on hover or overlaps
// the next piece of ice. Return rail stops in traversal order for either seat.
export function runRoute(bank: Element, roots: Element, fromTop: boolean) {
  const root = roots.getBoundingClientRect()
  const slots = Array.from(bank.querySelectorAll(':scope > div'), el => el.getBoundingClientRect())
  if (!fromTop) slots.reverse()
  const stops = slots.map(s => fromTop ? s.top : s.bottom)
  const last = slots.at(-1)
  stops.push(last ? (fromTop ? last.bottom : last.top) : (fromTop ? root.top : root.bottom))
  const end = root.top + root.height / 2
  stops.push(end)
  return { stops, end, count: slots.length }
}
