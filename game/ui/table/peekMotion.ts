import { cards } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { cardFlight } from './cardFlight.ts'
import type { DeckPeek } from './deckPeek.ts'
import { midX, previousFace } from './motionElements.ts'
import { afterBoardScroll, appendEffect, measureFlightMat, trackFlight } from './motionLifecycle.ts'
import { motionCard, motionText } from './motionText.ts'
import { pileDestination, receiptArea } from './pileAnchor.ts'
import './peekMotion.css'

function block(parent: Element, name: string, text?: string) {
  const el = document.createElement('div')
  el.className = name
  if (text) el.textContent = text
  parent.append(el)
  return el
}

export function showDeckPeek(table: HTMLElement, peek: DeckPeek, art: Artwork) {
  const stop = afterBoardScroll(table, () => {
    const { deck } = peek, ids = peek.kind === 'look' ? peek.ids : []
    const still = document.documentElement.classList.contains('still')
    const mat = measureFlightMat(table.querySelector('.arena')!)
    const pile = pileDestination(table, deck, mat.box, 'deck')
    const area = receiptArea(mat.box)
    const width = Math.min(peek.kind === 'peek' ? 190 : 285, area.width - 10)
    const rows = Math.min(ids.length, 5, Math.max(1, Math.floor((area.height - 35) / 38)))
    const size = rows ? Math.min(58, Math.floor((area.height - 35) / rows)) : 0
    const height = rows ? 27 + size * rows : Math.min(125, area.height - 8)
    const direction = pile.x <= midX(area) ? -1 : 1
    // Keep the short anonymous fan over its deck. The longer reading
    // list sits to one side so the looking player can still see the pile.
    const preferred = peek.kind === 'peek' ? pile.x - width / 2
      : direction < 0 ? pile.x + 43 : pile.x - 43 - width
    const left = Math.max(area.left + 5, Math.min(preferred, area.right - 5 - width))
    const top = Math.max(area.top + 4, Math.min(pile.y - height / 2, area.bottom - 4 - height))
    const slide = Math.min(16, direction < 0 ? left - area.left : area.right - left - width)
    const { layer, fx, moves } = cardFlight('deckPeek')
    layer.dataset.private = 'true'
    Object.assign(layer.style, { left: left + 'px', top: top + 'px', width: width + 'px' })
    layer.style.setProperty('--row', size + 'px')
    const header = block(layer, 'peekHeading')
    block(header, 'lossVisibility', motionText(msg(deck === 'corp' ? 'Top of R&D' : 'Top of stack')))
      .prepend(document.createElement('i'))
    if (rows < ids.length) header.append(' +' + (ids.length - rows))
    // Stagger out from the pile, then tuck away last entry first. Leave
    // the reading time and the underlying pile independent of that motion.
    const hold = (rows ? 1450 + 230 * rows : 950) / Math.max(1, duration(1))
    const span = hold + (still ? 0 : 300 + 70 * rows)
    fx(layer, still ? [{ opacity: 1 }, { opacity: 1 }] : [
      { opacity: 0 }, { opacity: 1, offset: 95 / span },
      { opacity: 1, offset: 1 - 95 / span }, { opacity: 0 },
    ], span)
    if (peek.kind === 'peek') {
      header.append(' · ' + peek.count)
      header.style.margin = 'auto'
      layer.style.height = height + 'px'
      // Fan identical backs together. No ordinal, copy handle or artwork
      // lookup belongs in the opponent's view, even with open hands.
      const n = Math.min(5, peek.count)
      const w = Math.min((height - 42) * .715, width / (1.4 + .45 * (n - 1)))
      for (let i = 0; i < n; i++) {
        const back = block(layer, 'peekSleeve')
        back.append(previousFace(deck))
        const pos = i - (n - 1) / 2
        const fan = { transform: `translateX(${pos * .45 * w}px) rotate(${pos * 5}deg)` }
        Object.assign(back.style, { ...fan, left: (width - w) / 2 + 'px', width: w + 'px' })
        const closed = { transform: 'translateY(6px) scale(.74)' }
        if (!still) fx(back, [
          { ...closed, easing: 'ease-out' }, { ...fan, offset: .2 },
          { ...fan, offset: .83, easing: 'ease-in' }, closed,
        ], span)
      }
    }
    for (const [i, id] of ids.slice(0, rows).entries()) {
      const card = cards[id]
      const entry = block(layer, 'peekEntry')
      const thumb = block(entry, 'lossThumb')
      if (card?.type === 'ice') thumb.dataset.ice = ''
      thumb.append(previousFace(deck, { id, uid: '' }, art))
      block(entry, 'peekNumber', String(i + 1))
      block(entry, 'peekTitle', card ? motionCard(card) : motionText(msg('Facedown')))
      if (still) continue
      const ms = span - 70 * i
      const edge = { opacity: 0, translate: direction * slide + 'px 0' }
      fx(entry, [
        { ...edge, easing: 'ease-out' }, { opacity: 1, translate: '0', offset: 165 / ms },
        { opacity: 1, translate: '0', offset: 1 - 135 / ms, easing: 'ease-in' }, edge,
      ], ms, 35 * i)
    }
    appendEffect(table, layer)
    return trackFlight(moves, () => layer.remove(), pile.el ? [mat, pile.el] : [mat])
  }, { receipt: true })
  // A new decision may already have drawn or reordered a card. Retire
  // even a peek still waiting for the board to finish panning.
  if (stop) stop.advance = () => false
  return stop
}
