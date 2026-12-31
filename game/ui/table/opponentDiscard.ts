import { cards } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import type { Face, Side } from '../../types.ts'
import type { Artwork } from '../cards/artwork.ts'
import { cardFlight, cardReveal, pose, type CardFlight } from './cardFlight.ts'
import { handOrigin, takeHandSlot, type HandSlot } from './handOrigins.ts'
import { holdHand, liftHand, part } from './handPickup.ts'
import { boardFlash, midX, midY, previousFace } from './motionElements.ts'
import { afterBoardScroll, appendEffect, groupFlights, measureFlightMat, trackReceipt } from './motionLifecycle.ts'
import { turnFace } from './faceTurn.ts'
import { motionCard, motionText } from './motionText.ts'
import { pileDestination, pilePath } from './pileAnchor.ts'
import type { DiscardMove } from './zoneMoves.ts'
import './opponentDiscard.css'

const { turn, face, peak, peakScale, settle, release } = cardReveal

type Point = { x: number; y: number }
type Position = Point & { width: number; angle: number }

// Deal each copy to its reading position, then gather the intact cards.
function spreadPath(from: Keyframe, { x, y, angle }: Position, pile: Point, read: number) {
  const span = read + 255
  const rest = pose(x, y, angle, 1)
  const frames: Keyframe[] = [
    { ...from, easing: 'cubic-bezier(.28,0,.22,1)' },
    { ...pose(x, y - 3, angle, peakScale), offset: peak / span, easing: 'ease-in-out' },
    { ...rest, offset: settle / span },
    { ...rest, opacity: 0, offset: settle / span },
    { ...rest, opacity: 0, offset: read / span },
    { ...rest, offset: read / span },
  ]
  const dx = pile.x - x, dy = pile.y - y, bend = Math.min(58, Math.hypot(dx, dy) * .18)
  for (let j = 1; j <= 20; j++) {
    const t = j / 20, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
    frames.push({
      ...pose(x + dx * u, y + dy * u - bend * bow,
        angle * (1 - u) + Math.sign(dx) * 8 * bow, 1 - .76 * u, Math.min(1, 6 * (1 - t))),
      offset: (read + 255 * t) / span,
    })
  }
  return { frames, span }
}

// Scale during flight can leave the compositor using a small raster
// for the whole pause. Hand off at the identical pose to a flat print.
type Flight = { slot?: HandSlot; from: Keyframe; at: Position; pile: Point; delay: number; read: number }
function flyCard(batch: CardFlight, side: Side, rest: HTMLElement, print: HTMLElement,
  { slot, from, at, pile, delay, read }: Flight) {
  const { fx } = batch, { width } = at
  const parent = slot ? liftHand(batch, slot, delay) : batch.layer
  const sheet = part(parent, 'discardSheet', 0, 0)
  sheet.style.width = width + 'px'
  const back = previousFace(side)
  if (slot) back.classList.add('departingBack')
  sheet.append(back)
  if (print.matches('.cardart')) {
    const front = print.cloneNode(true) as HTMLElement
    sheet.append(front)
    // Swap sides explicitly. WebKit can keep showing the top sleeve
    // past 90° if we rely on backface culling during this flight.
    fx(back, [
      { rotate: 'y 0deg', opacity: 1 }, { opacity: 1, offset: .5 },
      { opacity: 0, offset: .5 }, { rotate: 'y 180deg', opacity: 0 },
    ], face - turn, delay + turn, 'ease-in-out')
    fx(front, [{ rotate: 'y -180deg' }, { rotate: 'y 0deg' }], face - turn, delay + turn, 'ease-in-out')
  }
  const { frames, span } = spreadPath(from, at, pile, read)
  fx(sheet, frames, span, delay)
  fx(rest, [
    { opacity: 0, easing: 'step-end' }, { opacity: 1, offset: settle / read, easing: 'step-end' }, { opacity: 0 },
  ], read, delay)
}

export function opponentDiscard(table: HTMLElement, side: Side, group: DiscardMove[],
  positions: Map<string, DOMRect>, art: Artwork) {
  return discardSpread(table, side, group.map(d => ({ uid: '', id: side === 'runner' ? d.id : undefined })), art, positions)
}

// The access picker already has the right artwork and copy order. Turn
// just the represented copies once, never their buttons or labels. Opening
// a collapsed group or switching tabs doesn't repeat the breach.
function turnArchivesPicker(table: HTMLElement, group: Face[]) {
  const stop = groupFlights()
  if (document.documentElement.classList.contains('still')) return stop
  const slots = new Set(group.map(f => f.uid))
  const fronts: Element[] = []
  for (const row of table.querySelectorAll<HTMLElement>('dialog[open] [data-archive-uid]')) {
    if (!slots.has(row.dataset.archiveUid!)) continue
    const front = row.querySelector(':scope > img, .quickCardName > button > .quickPortrait > img')
    if (front) fronts.push(front)
  }
  // Small reveals need no geometry. For a long list, read the scroll
  // window before inserting any backs. Offscreen copies keep their badges.
  const port = fronts.length > 5 ? fronts[0].closest('.quickCards, .pickList')?.getBoundingClientRect() : undefined
  const visible = port ? fronts.filter(front => {
    const box = front.getBoundingClientRect()
    return box.bottom > port.top && box.top < port.bottom
  }) : fronts
  for (const front of visible) stop.add(turnFace(front, previousFace('corp'), 'Y'))
  return stop
}

export function showArchives(table: HTMLElement, group: Face[], art: Artwork) {
  if (table.querySelector('dialog[open]')) return turnArchivesPicker(table, group)
  return discardSpread(table, 'corp', group, art)
}

function discardSpread(table: HTMLElement, side: Side, group: Face[], art: Artwork, positions?: Map<string, DOMRect>) {
  const still = document.documentElement.classList.contains('still')
  const archives = !positions
  const hidden = !archives && side === 'corp'
  // Consume only anonymous outgoing sleeves. An open replay hand can
  // supply positions and faces for HQ. Neither belongs in this spread.
  const slots = still || !positions ? [] : group.map(() => takeHandSlot(positions, side))
  const fan = positions && handOrigin(positions, side)
  const hold = holdHand(slots.filter(slot => !!slot))
  return afterBoardScroll(table, () => {
    // The chooser can mount while the run pans to the central.
    if (archives && table.querySelector('dialog[open]')) return turnArchivesPicker(table, group)
    const arena = table.querySelector<HTMLElement>('.arena')!
    const stage = measureFlightMat(arena), mat = stage.box
    const seats = table.querySelector('.players')!.getBoundingClientRect()
    const pile = pileDestination(table, side, mat, 'discard')
    const batch = cardFlight('opponentDiscard', { fill: still ? 'none' : 'both' })
    const { layer, fx } = batch
    if (archives) layer.classList.add('archivesFlip')
    // Seats are above the mat or to its left. Let cards cross the
    // gutter and tuck behind the seat without covering its counters.
    // On a hinged screen the seats may be in the lower pane. An
    // Archives flip starts at the pile and stays on the mat.
    layer.style.clipPath = archives
      ? `inset(${mat.top}px ${innerWidth - mat.right}px ${innerHeight - mat.bottom}px ${mat.left}px)`
      : seats.right <= mat.left
      ? `inset(0 0 0 ${seats.right}px)` : `inset(${seats.bottom}px 0 0)`
    const compact = mat.height < 240
    if (compact) layer.dataset.compact = mat.height < 172 ? 'tiny' : ''
    layer.dataset.side = side
    const light = side === 'corp' ? '#ffb879' : '#73f5d7'
    layer.style.setProperty('--light', light)
    const tint = part(layer, 'discardTint', mat.x, mat.y)
    Object.assign(tint.style, { width: mat.width + 'px', height: mat.height + 'px' })
    // Folded seats have no fan. Read the fallback hand anchor only once.
    const hand = !still && !fan && slots.some(s => !s) ? pileDestination(table, side, mat, 'hand') : undefined
    const room = mat.width - 8, cx = midX(mat)
    // On tiny mats, reserve a line for the caption and let the name
    // cover the print's rules text so its artwork stays recognizable.
    const captionHeight = 25
    const height = compact ? Math.min(138, mat.height - captionHeight - 4) : mat.height - 102
    const total = group.length
    // One simultaneous Archives flip, even if the entire pile turns over.
    // If space runs out, show distinct prints and the size of each group.
    // Public Grip discards still paginate in choice order.
    const perPage = hidden ? 5 : Math.max(archives ? 3 : 1, Math.min(5, Math.floor(room / (archives ? 88 : 106))))
    const overflow = archives && total > perPage
    const copies = new Map<string, number>()
    const printKey = (f: Face) => f.id + '/' + (f.face ?? '')
    const display = overflow ? group.filter(f => {
      const key = printKey(f), n = copies.get(key) ?? 0
      copies.set(key, n + 1)
      return !n
    }) : group
    const shown = hidden || archives ? Math.min(perPage, display.length) : total
    let control: HTMLElement | undefined
    function fade(el: HTMLElement, start: number, end: number) {
      if (still) {
        el.style.opacity = '0'
        fx(el, [{ opacity: 1 }, { opacity: 1 }], end - start, start)
        return
      }
      const edge = 85 / (end - start)
      fx(el, [{ opacity: 0 }, { opacity: 1, offset: edge },
        { opacity: 1, offset: 1 - edge }, { opacity: 0 }], end - start, start)
    }
    let arrival = 0
    for (let i = 0; i < shown; i += perPage) {
      const n = Math.min(shown - i, perPage)
      const page = part(layer, 'discardPage', 0, 0)
      const titles = part(page, 'discardNames', 0, 0)
      const step = Math.min(190, room / n)
      const width = Math.max(1, Math.min(hidden ? 90 : n === 1 ? 169 : 138, step - 6, height * .715))
      const half = width / .715 / 2
      const y = compact ? Math.max(midY(mat), mat.top + captionHeight + half) : midY(mat) - 13
      titles.style.setProperty('--name-space', (mat.bottom - y - half - 6) + 'px')
      const header = part(page, 'discardHeading', cx, y - half - (compact ? 13 : 19))
      header.style.maxWidth = room + 'px'
      header.textContent = archives
        ? motionText(msg('Archives')) + ' · ' + motionText(msg('Faceup')) + ' +' + total
        : motionText(msg('Discarded {0}', total))
      if (!hidden && !archives && total > perPage) header.append(' · ' + (i + 1) + '–' + (i + n))
      const canWrap = !compact && y - half - mat.top >= 50
      if (!archives) pilePath(header, hidden ? 'HQ' : 'Grip', { showOrigin: canWrap || room >= 400 })
      const start = arrival
      const leave = start + (hidden ? 470 + 75 * (n - 1) : n === 1 ? release : release + 160 * n)
      // A sighted shortcut to the persistent, keyboard-accessible receipt.
      // Keep its target steady during a long press. Never intercept the mat
      // outside this label or leave an invisible target once the fan folds.
      if (overflow && table.querySelector('[data-archives-review]')) {
        const viewAll = document.createElement('span')
        viewAll.textContent = motionText(msg('View all')) + ' ›'
        header.textContent = motionText(msg('Faceup')) + ' +' + total
        header.classList.add('archivesOverflow')
        header.append(viewAll)
        control = header
        header.onpointerdown = e => {
          if (!e.isPrimary || e.button) return
          header.setPointerCapture(e.pointerId)
          for (const move of batch.moves) if (move.playState === 'running') move.pause()
        }
        header.onlostpointercapture = () => {
          for (const move of batch.moves) if (move.playState === 'paused') move.play()
        }
        header.onclick = e => {
          e.stopPropagation()
          if (e.detail && !header.contains(document.elementFromPoint(e.clientX, e.clientY))) return
          table.querySelector<HTMLButtonElement>('[data-archives-review]')?.click()
          stop()
        }
        if (!still) fx(header, [{ visibility: 'visible' }, { visibility: 'hidden' }], leave + 85)
      }
      const stagger = archives ? 0 : 44
      arrival = leave + (still ? 0 : 255 + stagger / 2 * (n - 1))
      if (still) fade(page, start, arrival)
      else {
        fade(header, start + 35, leave + 85)
        fade(titles, start + face - 76 + (n - 1) * stagger, leave + 85)
      }
      for (let j = 0; j < n; j++) {
        const f = display[i + j]
        const id = f.id
        const card = id && cards[id]
        const u = j - (n - 1) / 2
        const x = cx + u * (hidden ? width * .54 : step), angle = u * (hidden ? 9 : 1.8)
        const delay = start + j * stagger, slot = slots[i + j]
        if (card || (hidden && !j)) {
          const tag = part(titles, 'discardTitle', hidden ? cx : x, y + half + 4)
          tag.textContent = card ? motionCard({ id, face: f.face }) : motionText(msg('Facedown'))
          const copiesShown = overflow && copies.get(printKey(f))
          if (copiesShown && copiesShown > 1) {
            const count = document.createElement('b')
            count.textContent = ' ×' + copiesShown
            tag.append(count)
          }
          tag.style.width = (hidden || n === 1 ? Math.min(245, room) : step - 4) + 'px'
        }
        const at = { x, y: y + Math.abs(u) * 3, width, angle }
        const rest = part(page, 'discardRest', at.x, at.y)
        rest.style.width = width + 'px'
        rest.style.rotate = angle + 'deg'
        const print = previousFace(side, card ? f : undefined, art)
        if (card) print.classList.add('discardPrint')
        else if (slot) print.classList.add('departingBack')
        rest.append(print)
        if (still) continue
        const box = slot?.box ?? fan
        const from = archives ? pose(pile.x, pile.y, 0, .3, 0) : pose(box ? midX(box) : hand!.x, box ? midY(box) : hand!.y,
          slot?.angle ?? 0, (slot?.width ?? 42) / width, slot && !i ? 1 : 0)
        const read = leave - delay + (n - j - 1) * stagger / 2
        flyCard(batch, side, rest, print, { slot, from, at, pile, delay, read })
      }
    }
    fade(tint, still ? 0 : 60, arrival)
    if (pile.el && !still)
      batch.moves.push(boardFlash(pile.el, { color: light, style: 'halo', ms: 263, delay: arrival, peak: .24 }))
    appendEffect(table, layer)
    const stop = trackReceipt(batch, stage, { anchors: pile.el ? [pile.el] : [], still, control })
    return stop
  }, { receipt: true, hold })
}
