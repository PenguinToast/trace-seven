import { cardPrintings, isPrinting, type Printings } from '../poolPrintings.ts'
import { visiblePrintings } from '../matchPrintings.ts'
import type { View } from '../types.ts'

// Check codes once, then collect only cards actually visible on the chosen
// branch. A hidden deck must not affect a limited replay or its size limit.
export function collectReplayPrintings(all: Printings | undefined, header: { printings?: Printings }) {
  if (!all) return
  const pending: Printings = Object.create(null)
  for (const id of Object.keys(cardPrintings)) {
    if (Object.hasOwn(all, id) && isPrinting(id, all[id])) pending[id] = all[id]
  }
  let remaining = Object.keys(pending).length
  if (!remaining) return
  return (board: Partial<View>) => {
    if (!remaining) return 0
    const seen = visiblePrintings(pending, board)
    if (!seen) return 0
    // Catalog slugs and printing codes are ASCII. Charge the header once.
    let bytes = 0
    for (const id of Object.keys(seen)) {
      if (!header.printings) {
        header.printings = {}
        bytes += ',"printings":{}'.length
      }
      header.printings[id] = pending[id]
      bytes += id.length + pending[id].length + 6
      delete pending[id]
      remaining--
    }
    return bytes
  }
}
