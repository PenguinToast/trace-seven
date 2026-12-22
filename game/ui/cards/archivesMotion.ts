import { Component, type RefObject } from 'react'
import { duration } from '../animationSpeed.ts'
import { glide } from '../table/glide.ts'
import { trackFlight, type FlightStop } from '../table/motionLifecycle.ts'
import { pickMotion } from './pickMotion.ts'
import type { archivesRows } from './useArchivesOrder.ts'

type Props = { list: RefObject<HTMLOListElement | null>; rows: ReturnType<typeof archivesRows>; quote: string }
type Tile = { el: HTMLElement; box: DOMRect; count: number }
type Snapshot = {
  slots: Map<string, Tile>
  footer: DOMRect
  frame: DOMRect
  port: DOMRect
}

// Read the painted positions immediately before React applies the offer,
// not on tap: the player can scroll or the request can fail. Drag has its
// own feedback. Measure nothing on a pending request or pointer frame.
export class ArchivesMotion extends Component<Props> {
  private stop?: FlightStop

  getSnapshotBeforeUpdate(prev: Props): Snapshot | null {
    const { list, quote, rows } = this.props
    const el = list.current
    if (!el || (prev.quote === quote && prev.rows.length === rows.length) || !pickMotion(el)) return null
    const port = el.getBoundingClientRect(), slots = new Map<string, Tile>()
    const dialog = el.closest('dialog')!
    for (const [i, row] of prev.rows.entries()) {
      const tile = el.children[i] as HTMLElement
      const box = tile.getBoundingClientRect()
      if (box.bottom <= port.top || box.top >= port.bottom) continue
      const old = { el: tile, box, count: row.copies.length }
      for (const a of row.copies) if (a.card) slots.set(a.card, old)
    }
    return { slots, port, footer: el.nextElementSibling!.getBoundingClientRect(),
      frame: (dialog.querySelector('.archivesFrame') ?? dialog).getBoundingClientRect() }
  }

  componentDidUpdate(prev: Props, _: unknown, before?: Snapshot | null) {
    if (!before) {
      // A reorder takes ownership of the row transforms.
      if (this.stop && (this.props.rows !== prev.rows || this.props.list.current?.querySelector('[data-drag]'))) this.stop()
      return
    }
    this.stop?.()
    const { rows, quote } = this.props
    const list = this.props.list.current!, footer = list.nextElementSibling as HTMLElement
    const dialog = list.closest('dialog')!, frame = dialog.getBoundingClientRect()
    const port = list.getBoundingClientRect(), footerY = footer.getBoundingClientRect().top
    const fits = list.scrollHeight <= list.clientHeight + 1 && dialog.scrollHeight <= dialog.clientHeight + 1
    const removed = new Set(before.slots.values())
    const ends = rows.map((row, i) => {
      const el = list.children[i] as HTMLElement
      const old = row.a.card ? before.slots.get(row.a.card) : undefined
      for (const a of row.copies) if (a.card) removed.delete(before.slots.get(a.card)!)
      return { el, old, box: el.getBoundingClientRect(), count: row.copies.length }
    })
    const moves: Animation[] = []
    const layers: HTMLElement[] = []
    const ms = duration(226), ease = 'cubic-bezier(.42,0,.22,1)'
    function layer(name: string) {
      const el = document.createElement('span')
      el.className = name
      el.setAttribute('aria-hidden', 'true')
      el.inert = true
      layers.push(el)
      dialog.append(el)
      return el
    }
    let end: Animation | undefined
    function slide(el: HTMLElement, dy: number, scale = 1) {
      const motion = glide(el, undefined, 0, dy, ms, 1, scale, ease)
      if (motion) {
        end = motion.move
        moves.push(end)
      }
    }
    // Stretch only the temporary dialog background. Labels, controls and
    // scroll geometry keep their final sizes throughout the transition.
    if (fits && Math.abs(before.frame.height - frame.height) > 2) {
      slide(layer('archivesFrame'), 0, before.frame.height / frame.height)
    }
    slide(footer, before.footer.top - footerY)
    const seen = new Set<Tile>()
    for (const { el, old, box, count } of ends) {
      if (box.bottom <= port.top || box.top >= port.bottom) continue
      if (!old || seen.has(old)) {
        moves.push(el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: ms, easing: ease }))
      } else {
        slide(el, old.box.top - box.top)
        if (count !== old.count) {
          moves.push(el.firstElementChild!.animate([{ opacity: .35 }, { opacity: 1 }], { duration: ms }))
        }
        seen.add(old)
      }
    }
    // Only retire a visible public title when the whole row left. Never
    // leave an old command, facedown card or copy number on the board.
    if (quote !== prev.quote) for (const { el, box } of removed) {
      const name = el.querySelector('.quickCardName [aria-haspopup] > span:last-child')
      if (!name || !el.dataset.archiveUid || box.top < before.port.top - 1 || box.bottom > before.port.bottom + 1) continue
      const ghost = layer('quickDeparture')
      ghost.style.left = box.left - frame.left + 'px'
      ghost.style.top = box.top - frame.top + 'px'
      ghost.style.width = box.width + 'px'
      const thumb = el.querySelector('.quickPortrait > img:not(.faceReverse)')
      if (thumb) ghost.append(thumb.cloneNode())
      ghost.append(name.cloneNode(true))
      moves.push(ghost.animate([{ opacity: 1 }, { opacity: 0, translate: '16px 0' }],
        { duration: ms * .49, easing: 'ease-out', fill: 'forwards' }))
    }
    if (moves.length) this.stop = trackFlight(moves, () => {
      for (const el of layers) el.remove()
      this.stop = undefined
    }, [list], { input: 'keep', end })
    else for (const el of layers) el.remove()
  }
  componentWillUnmount() { this.stop?.() }
  render() { return null }
}
