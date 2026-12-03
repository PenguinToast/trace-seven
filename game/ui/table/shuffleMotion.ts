import type { ShuffleEvent } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, boardFlash, clearFlight, previousFace } from './motionElements.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { pileName } from './piles.ts'
import type { ZoneMove } from './zoneMoves.ts'
import './shuffleMotion.css'

const pose = (x: number, y: number, angle: number, scale: number, opacity = 1) => ({
  transform: `translate(${x}px, ${y}px) rotate(${angle}deg) scale(${scale})`, opacity,
})

// Keep the two halves in alternating paint order. Only the incoming half
// leaves the source. A search or a private origin cuts the deck in place.
function riffle(layer: HTMLElement, moves: Animation[], table: Element, mat: DOMRect, event: ShuffleEvent, transfers: ZoneMove[]) {
  const { side, from, count } = event
  const delay = transfers.some(e => e.destination === 'deck') ? 360 : 0
  const deck = pileDestination(table, side, mat, 'deck')
  const pile = from && count ? pileDestination(table, side, mat, from) : undefined
  const incoming = pile?.el && Math.hypot(pile.x - deck.x, pile.y - deck.y) > 36 ? pile : undefined
  const central = deck.el?.matches('.node span') ? deck.el : undefined
  const size = central ? Math.min(54, central.getBoundingClientRect().width * .94) : 32
  const x = Math.max(size, Math.min(innerWidth - size, deck.x)), y = deck.y
  const dir = incoming && incoming.x > x ? -1 : 1
  // A folded stack sits at the bottom edge of the Runner's panel. Keep
  // its fan inside that seat, clear of the Corp centrals just below.
  const rise = (y < size * 2.7 || deck.el && !central && y < innerHeight / 2 ? 1 : -1) * size
  const span = incoming ? 624 : 454
  const n = incoming ? Math.min(3, count!) : 2
  for (let k = 0; k < 2 * n + 1; k++) {
    const back = previousFace(side)
    back.style.width = size + 'px'
    layer.append(back)
    const half = k % 2 ? -1 : 1
    const rank = (k - n) * 2 / n
    const shift = half * dir
    const fan = pose(x + rank * dir * size * .12, y + rise * .67 + rank * 2, rank * dir * 6, .98)
    const square = pose(x, y + rise * .23, 0, .91)
    const settle = pose(deck.x, y, 0, .4, 0)
    let wait = 0
    let frames: Keyframe[]
    if (incoming && half < 0) {
      const j = (k - 1) / 2
      wait = j * 65
      const dx = x - incoming.x + shift * size * (.23 + .14 * j)
      const dy = y + rise * .76 - incoming.y
      const arc = rise * (.89 + .18 * j)
      frames = Array.from({ length: 25 }, (_, i) => {
        const t = i / 24, s = t * t * (3 - 2 * t), bow = 4 * t * (1 - t)
        return {
          ...pose(incoming.x + dx * s, incoming.y + dy * s + arc * bow,
            shift * ((16 - 6 * j) * s + (14 - 6 * j) * bow), .29 + .64 * s + .31 * bow, Math.min(1, t * 5)),
          offset: .62 * t,
        }
      })
      frames.push({ ...fan, offset: .77 }, { ...square, offset: .9 }, settle)
    } else {
      wait = incoming ? 89 : 0
      frames = [
        pose(deck.x, y, 0, .38, 0),
        { ...pose(x + shift * size * .2, y + rise * .4, shift * 9, .83), offset: .21 },
        { ...pose(x + size * (shift * .36 + rank * dir * .1), y + rise * .76 + rank * 3, shift * 10 + rank * dir * 5, .93), offset: .51 },
        { ...fan, offset: .73 }, { ...square, offset: .89 }, settle,
      ]
    }
    moves.push(back.animate(frames, {
      duration: duration(span - wait), delay: duration(delay + wait), fill: 'both',
      easing: incoming && half < 0 ? 'linear' : 'ease-in-out',
    }))
  }
  const arrival = delay + span - 98
  if (deck.el) moves.push(boardFlash(deck.el, { color: '#a6e8ff', style: 'halo', ms: 295, delay: arrival, peak: .3 }))
  const namedDeck = transfers.some(e => e.from === 'deck' || e.destination === 'deck')
  if (count ? !central || count > n : !central && !namedDeck) {
    const title = pileName(side, 'deck') + (count ? ' +' + count : ' · Shuffle')
    const label = pileCaption(layer, deck, title)
    moves.push(label.animate([{ opacity: 0 }, { opacity: 1, offset: .16 }, { opacity: 1, offset: .73 }, { opacity: 0 }],
      { delay: duration(arrival), duration: duration(417) }))
  }
}

export function animateShuffle(events: ShuffleEvent[], transfers: ZoneMove[]) {
  const table = document.querySelector<HTMLElement>('.table')!
  const arena = table.querySelector<HTMLElement>('.arena')!
  return afterBoardScroll(arena, () => {
    const mat = arena.getBoundingClientRect()
    const layer = document.createElement('div')
    layer.className = 'riffle'
    layer.setAttribute('aria-hidden', 'true')
    table.append(layer)
    const moves: Animation[] = []
    // One shuffle per deck even when a replay advances several steps.
    for (const event of new Map(events.map(e => [e.side, e])).values()) {
      riffle(layer, moves, table, mat, event, transfers.filter(e => e.side === event.side))
    }
    return clearFlight(layer, moves)
  })
}
