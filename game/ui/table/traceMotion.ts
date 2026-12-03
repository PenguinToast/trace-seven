import type { TraceBid } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll } from './motionLifecycle.ts'
import { runLight, runnerBox } from './runLight.ts'

function source(table: Element, uid: string) {
  const key = '"' + CSS.escape(uid) + '"'
  const ice = table.querySelector('.icebank [data-uid=' + key + ']')
  // The operation may already be in Archives. Never aim at a different
  // copy or use the next trace's panel for a just-resolved bid.
  return visibleBox(ice?.closest('.icebank > div')) ??
    visibleBox(table.querySelector('.flash[data-compact][data-play-uid=' + key + ']')) ??
    visibleBox(table.querySelector('.traceBid[data-trace-uid=' + key + '] header button')) ??
    visibleBox(table.querySelector('.pilot.corp .avatar')) ??
    visibleBox(table.querySelector('.pilot.corp .ident'))
}

// Approach from above or below the portrait when possible, leaving the
// identity name legible. On narrow boards the seats are side by side.
function route(from: DOMRect, to: DOMRect) {
  const x = midX(to), y = midY(to)
  const startX = Math.max(from.left, Math.min(from.right, x))
  const startY = Math.max(from.top, Math.min(from.bottom, y))
  const start = `M${startX} ${startY}`
  if (startY < to.top - 12 || startY > to.bottom + 12) {
    const end = startY < y ? to.top - 4 : to.bottom + 4
    return `${start} L${x} ${end + (startY - end) * .25} V${end}`
  }
  return `${start} L${startX < x ? to.left - 4 : to.right + 4} ${y}`
}

export function animateTrace(bid: TraceBid, success?: boolean) {
  const ident = document.querySelector<HTMLElement>('.table .pilot.runner .ident')
  if (!ident) return
  return afterBoardScroll(ident, () => {
    const table = ident.closest('.table')!
    const to = runnerBox(table)
    if (!to) return
    const from = source(table, bid.uid)
    const { svg, path, moves, finish } = runLight('traceLock')
    const evade = success === false
    if (success !== undefined) svg.dataset.result = success ? 'hit' : 'evade'
    if (from) {
      const line = route(from, to)
      for (const width of [9, 2]) {
        const beam = path(line, width)
        beam.style.strokeDasharray = '100 102'
        const opacity = width > 2 ? .23 : .94
        moves.push(beam.animate(evade ? [
          { strokeDashoffset: 0, opacity },
          { strokeDashoffset: 100, opacity: 0 },
        ] : [
          { strokeDashoffset: 100, opacity },
          { strokeDashoffset: 0, opacity, offset: .62 },
          { strokeDashoffset: 0, opacity: 0 },
        ], { duration: duration(345), easing: 'ease-out' }))
      }
    }
    for (const u of [-1, 1]) for (const v of [-1, 1]) {
      const x = midX(to) + u * (to.width / 2 + 4), y = midY(to) + v * (to.height / 2 + 4)
      const corner = path(`M${x - 9 * u} ${y} H${x} v${-9 * v}`, success ? 3 : 2)
      corner.classList.add('reticle')
      const shift = (n: number) => `${n * u}px ${n * v}px`
      moves.push(corner.animate(evade ? [
        { translate: shift(0), opacity: 1 },
        { translate: shift(13), opacity: 0 },
      ] : [
        { translate: shift(10), opacity: 0 },
        { translate: shift(-2), opacity: 1, offset: .4 },
        { translate: shift(0), opacity: 1, offset: .55 },
        { opacity: 1, offset: .78 },
        { opacity: 0 },
      ], duration(success ? 485 : 390)))
    }
    return finish()
  })
}
