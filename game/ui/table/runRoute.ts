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
