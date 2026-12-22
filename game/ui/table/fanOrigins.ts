import type { View } from '../../types.ts'

// getSnapshotBeforeUpdate runs before the table's layout effect. Hand off
// just the departing rectangles for that exact projection, never the art.
const departures = new WeakMap<View, Map<string, DOMRect>>()
const slots = new WeakSet<DOMRect>()

export function captureFanSlot(view: View, uid: string, box: DOMRect, fallback = false) {
  let pending = departures.get(view)
  if (!pending) departures.set(view, pending = new Map())
  if (fallback && pending.has(uid)) return
  pending.set(uid, box)
}

export function takeFanSlots(view: View, positions: Map<string, DOMRect>) {
  const pending = departures.get(view)
  if (!pending) return
  departures.delete(view)
  for (const [uid, box] of pending) {
    slots.add(box)
    positions.set(uid, box)
  }
}

// A floating fan, score tray or drawer can extend past the mat. Its
// viewport position must not scroll with or be clipped to the board.
export function inHostFan(box?: DOMRect) {
  return !!box && slots.has(box)
}

// The board can sit inside a stacking context. Use the fan's own
// portal root so the cut is visible even as the panel shrinks.
export function appendFanFlight(layer: HTMLElement) {
  const portal = document.querySelector('dialog[open] [data-score-pile]')?.closest('dialog') ??
    document.querySelector('.hostFan')?.parentElement ?? document.body
  layer.style.zIndex = '26'
  portal.append(layer)
}
