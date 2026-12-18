import type { Side } from '../../types.ts'
import { cardFlight } from './cardFlight.ts'
import { appendEffect, startTogether, trackFlight } from './motionLifecycle.ts'
import { pileDestination } from './pileAnchor.ts'
import { sever, trashImpact, trashStagger } from './trashCut.ts'

// Take over the displayed page only when the reading beat ends. The
// table can resize or advance during that beat. Copy these public faces
// and their captions, never look the cards up in the current game state.
export function cutPool(page: HTMLElement, side: Side, next: () => void) {
  const table = page.closest('.table')!
  const grid = page.querySelector<HTMLElement>('.poolItems')!
  const end = pileDestination(table, side, page.parentElement!.getBoundingClientRect(), 'discard')
  const items = [...grid.children].map(item => ({ item, box: item.getBoundingClientRect() }))
  const { fontSize, lineHeight, padding } = getComputedStyle(items[0].item.lastElementChild!)

  const batch = cardFlight('trashFlight poolTrash')
  batch.layer.dataset.motionLayer = ''
  batch.layer.style.fontSize = fontSize
  batch.layer.style.lineHeight = lineHeight
  batch.layer.style.setProperty('--caption-padding', padding)
  let arrival = 0
  for (const [i, { item, box }] of items.entries()) {
    arrival = sever(batch, box, end, item.cloneNode(true) as HTMLElement, side,
      i * trashStagger, items.length > 1)
  }
  // One impact for the batch. A quick install may already have taken a
  // copy out of the Heap, so don't suggest a second change to its count.
  const impact = trashImpact(batch, end, arrival)
  batch.fx(page, [{ opacity: 1 }, { opacity: 0 }], 180, arrival - 310)
  grid.style.visibility = 'hidden'
  appendEffect(table, batch.layer)
  startTogether(batch.moves)
  let active = true
  const stop = trackFlight(batch.moves, () => {
    batch.layer.remove()
    page.style.visibility = 'hidden'
    if (active) next()
  }, end.el ? [page, end.el] : [page], { end: impact, input: 'keep' })
  return () => { active = false; stop() }
}
