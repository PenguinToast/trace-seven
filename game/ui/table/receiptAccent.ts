import { cards } from '../../catalog.ts'
import type { Artwork } from '../cards/artwork.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { previousFace } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import { drawAccent, type PlayAccent } from './playAccent.ts'

// A choice grid or damage receipt can own the mat as soon as the card
// resolves. Put its print on the same surface without moving any controls.
export function receiptPrint(flight: CardFlight, id: string, art: Artwork, accent: PlayAccent, ms: number, kind: string) {
  const box = document.createElement('div')
  box.className = 'receiptPrint ' + kind
  const print = document.createElement('div')
  print.className = 'playFace'
  print.append(previousFace(cards[id].side, { id, uid: '' }, art))
  drawAccent(accent, print, (el, frames) => flight.fx(el, frames, ms))
  flight.fx(print, [
    { opacity: 0, transform: 'translateY(9%) scale(.86)', easing: 'ease-out' },
    { opacity: 1, transform: 'none', offset: .14 },
    { opacity: 1, transform: 'none', offset: .85, easing: 'ease-in' },
    { opacity: 0, transform: 'scale(.94)' },
  ], ms)
  box.append(print)
  flight.layer.append(box)
  return box
}

export function spotlight(table: Element, art: Artwork, id: string, accent: PlayAccent, ms: number, kind: string) {
  const flight = cardFlight('receiptFocus')
  receiptPrint(flight, id, art, accent, ms, kind)
  const dialog = table.querySelector('dialog[open]:has(.pickSheet)')
  const summary = dialog?.querySelector<HTMLElement>('.pickSummary')
  const sheet = dialog?.querySelector<HTMLElement>('.pickSheet')
  const list = sheet?.querySelector<HTMLElement>('.pickList')
  // On short panes the summary sits beside the choices. Elsewhere
  // it's display:contents above the list. Keep the tappable cards clear.
  if (sheet && list && summary) {
    const { style } = flight.layer
    if (summary.offsetHeight) {
      style.left = summary.offsetLeft + 'px'
      style.width = summary.offsetWidth + 'px'
      style.height = summary.offsetHeight + 'px'
    } else style.height = list.offsetTop + 'px'
  }
  const parent = sheet ?? table.querySelector('.publicPool') ?? table
  parent.append(flight.layer)
  return clearFlight(flight.layer, flight.moves, parent)
}
