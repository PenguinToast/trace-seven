import { midX, midY, visibleBox } from '../table/motionElements.ts'
import { trackFlight } from '../table/motionLifecycle.ts'

export function pickMotion(el: HTMLElement) {
  return !el.closest('.still') && !matchMedia('(prefers-reduced-motion: reduce)').matches
}

// Preserve the caption and crop as the tile leaves its grid. The copy
// must never participate in board lookups, inspection or shortcuts.
export function copyChoiceTile(cell: HTMLElement, box: DOMRect) {
  const tile = cell.cloneNode(true) as HTMLElement
  tile.inert = true
  for (const el of [tile, ...tile.querySelectorAll('button')]) {
    for (const key of ['uid', 'preview', 'keycap', 'action', 'handCard']) delete el.dataset[key]
  }
  tile.querySelector('img')?.removeAttribute('loading')
  tile.toggleAttribute('data-full-art', !!cell.closest('[data-full-art]'))
  tile.style.height = box.height + 'px'
  return tile
}

export function handPicks(table: HTMLElement, keys: string[]) {
  const grid = table.querySelector<HTMLElement>('.pickSheet .pickFaces')
  if (!grid || !pickMotion(grid)) return
  const bounds = grid.getBoundingClientRect()
  const picks = new Map<string, { box: DOMRect; tile: HTMLElement }>()
  for (const button of grid.querySelectorAll<HTMLElement>('[data-hand-card]')) {
    if (!keys.includes(button.dataset.action!)) continue
    const cell = button.parentElement!, box = cell.getBoundingClientRect()
    if (box.top < bounds.top || box.bottom > bounds.bottom) continue
    picks.set(button.dataset.handCard!, { box, tile: copyChoiceTile(cell, box) })
  }
  return picks
}

// Animate an inert copy only. Never move a touch target, delay the choice,
// or keep flying to a slot after the player has scrolled or chosen again.
export function travelPick(from: DOMRect | undefined, slot: HTMLImageElement | null) {
  if (!from?.width || !slot || !pickMotion(slot)) return
  const to = visibleBox(slot)
  if (!to) return
  const card = document.createElement('img')
  card.src = slot.src
  card.alt = ''
  card.className = 'pickFlight'
  const width = Math.min(from.width, from.height * 5 / 7)
  card.style.width = width + 'px'
  const layer = slot.closest('dialog') ?? document.body
  layer.append(card)
  const box = card.getBoundingClientRect()
  const pose = (t: number, rotate: number, rise: number) => ({
    translate: (midX(from) * (1 - t) + midX(to) * t - midX(box)) + 'px ' +
      (midY(from) * (1 - t) + midY(to) * t - midY(box) - rise) + 'px',
    scale: String(1 - t + to.width / width * t), rotate: rotate + 'deg',
  })
  const tilt = midX(from) > midX(to) ? -8 : 8
  const flight = card.animate([pose(0, 0, 0), pose(.52, tilt, 18), pose(1, 0, 0)],
    { duration: 310, easing: 'cubic-bezier(.2,.6,.2,1)' })
  slot.style.visibility = 'hidden'
  return trackFlight([flight], () => {
    card.remove()
    slot.style.visibility = ''
  }, [slot])
}
