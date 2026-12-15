import { msg } from '../../engine/messages.ts'
import { motionCard, motionText } from './motionText.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import type { CardFlight, Landing } from './cardFlight.ts'
import { spreadLayout, spreadShade } from './cardSpread.ts'
import { settledCenter } from './glide.ts'
import { midX, previousFace } from './motionElements.ts'
import { pileDestination } from './pileAnchor.ts'
import type { RevealedCard, ZoneMove } from './zoneMoves.ts'
import './revealMotion.css'

type Point = { x: number; y: number }
const pose = (at: Point, scale = 1, angle = 0) =>
  `translate(${at.x}px,${at.y}px) rotate(${angle}deg) scale(${scale})`

// Leave the decision panel usable. Keep the group together so a large
// reveal never holds up play with a series of separate flips.
function layout(mat: DOMRect, n: number) {
  const limit = n === 1 ? 204 : 158
  function fit(count: number, top: number) {
    const area = new DOMRect(mat.x, top, mat.width, mat.bottom - top - 34)
    return spreadLayout(area, count, area.top + area.height * .43, limit, 3)
  }
  let count = Math.min(n, 15)
  let spread = fit(count, mat.top)
  // On short screens the seats take up most of the height above the
  // servers. Borrow that space only if it makes more of the group legible.
  if (spread.width < (n === 1 ? 96 : 69) && mat.top > 8) {
    const expanded = fit(count, 8)
    if (expanded.width > spread.width) spread = expanded
  }
  while (count > 2 && spread.width < 54)
    spread = fit(--count, Math.min(8, mat.top))
  return spread
}

// Hide precisely the portion the receiving fan clips as the back settles.
export function arrivalLayer(batch: CardFlight, parent: Element, end: Landing | undefined, arrival: number) {
  const fan = end?.slot?.el.closest('.opponentFan')
  if (!fan) return parent
  const box = fan.getBoundingClientRect()
  const { y } = settledCenter(fan, box)
  const top = y - box.height / 2, bottom = y + box.height / 2
  const mask = document.createElement('div')
  mask.className = 'recallMask'
  parent.append(mask)
  batch.fx(mask, [{ clipPath: 'inset(0px)' },
    { clipPath: `inset(${Math.max(0, top)}px 0 ${Math.max(0, innerHeight - bottom)}px)` }], 126, arrival - 126)
  return mask
}

export function flashReveals(
  batch: CardFlight, table: Element, mat: DOMRect, reveals: RevealedCard[],
  landings: Map<ZoneMove, Landing>, art: Artwork,
) {
  const { layer, moves, fx } = batch
  const arrivals = new Map<ZoneMove, { piece: HTMLElement; time: number }>()
  if (!reveals.length) return arrivals
  // A modal is above every board layer. Turn the cards in place there,
  // leaving their action labels visible and usable throughout the flip.
  const picks = table.querySelectorAll('.pickSheet .pickReveal')
  if (picks.length) {
    picks.forEach((el, i) => moves.push(el.animate([
      { transform: 'perspective(420px) rotateY(180deg)' },
      { transform: 'perspective(420px) rotateY(0deg)' },
    ], { duration: duration(245), delay: duration(Math.min(i * 35, 164)), easing: 'ease-in-out', fill: 'backwards' })))
    return arrivals
  }
  const spread = layout(mat, reveals.length)
  const { width, stages, top, height } = spread
  if (width < 32) return arrivals
  const multi = reveals.length > 1
  const hidden = reveals.length - stages.length
  const leave = multi ? 1080 + stages.length * 18 : 874
  const stage = document.createElement('div')
  stage.className = 'revealFlight ' + cards[reveals[0].id].side
  layer.append(stage)
  const shade = spreadShade(stage, mat, spread)
  const badge = document.createElement('span')
  badge.className = 'revealBadge'
  badge.style.left = midX(mat) + 'px'
  badge.style.top = top + height + 5 + 'px'
  badge.textContent = motionText(hidden ? msg('Revealed · {0} of {1}', stages.length, reveals.length)
    : multi ? msg('Revealed {0}', reveals.length) : msg('Revealed'))
  stage.append(badge)
  for (const el of [shade, badge]) fx(el, [
    { opacity: 0 }, { opacity: 1, offset: .13 }, { opacity: 1, offset: .86 }, { opacity: 0 },
  ], leave - 30, 129)

  const origins = new Map<string, Point>()
  stages.forEach((at, i) => {
    const { id, from, move } = reveals[i]
    const side = cards[id].side
    const key = side + '/' + from
    // A public card name is not permission to point at a particular
    // facedown installation or identify a slot in a hidden hand.
    if (!origins.has(key) && from && from !== 'installed')
      origins.set(key, pileDestination(table, side, mat, from))
    const origin = origins.get(key) ?? { x: at.x, y: at.y + 25 }
    const end = move && landings.get(move)
    const start = Math.min(164, i * 35)
    const exit = end ? 305 : 212
    const span = leave + exit - start
    const piece = document.createElement('div')
    piece.className = 'recallCard ' + side
    piece.style.width = width + 'px'
    const sheet = document.createElement('div')
    sheet.className = 'revealSheet'
    const back = previousFace(side)
    const face = previousFace(side, { id, uid: '' }, art)
    sheet.append(back, face)
    piece.append(sheet)
    arrivalLayer(batch, stage, end, leave + exit).append(piece)

    const slot = end?.slot
    const hiddenSlot = slot?.el.matches('.fanBack')
    if (hiddenSlot) back.classList.add('departingBack')
    const tilt = slot?.angle ?? 0
    // Only an explicitly linked move continues to a hand. Other reveals
    // close where they were shown, leaving any later choice ambiguous.
    const finish = end ? pose(end, slot ? slot.width / width : .15, tilt)
      : pose({ x: at.x, y: at.y + 12 }, .82)
    fx(piece, [
      { transform: pose(origin, .17, origin.x < at.x ? -9 : 9), opacity: 0, easing: 'cubic-bezier(.2,.65,.28,1)' },
      { opacity: 1, offset: 55 / span },
      { transform: pose(at, 1.03), offset: 237 / span, easing: 'ease-out' },
      { transform: pose(at), offset: 309 / span },
      { transform: pose(at), offset: (leave - start) / span, easing: 'cubic-bezier(.6,0,.3,1)' },
      { opacity: 1, offset: 1 - (end ? 52 : 174) / span },
      { transform: finish, opacity: 0 },
    ], span, start)

    const sleeve = { transform: 'rotateY(0deg)' }, faceup = { transform: 'rotateY(-180deg)' }
    const flip: Keyframe[] = [sleeve, { ...sleeve, offset: 63 / span, easing: 'ease-in-out' },
      { ...faceup, offset: 234 / span }]
    if (end && (!slot || hiddenSlot)) flip.push({ ...faceup, offset: (leave - start + 40) / span, easing: 'ease-in-out' },
      { ...sleeve, offset: (leave - start + 200) / span }, sleeve)
    else flip.push(faceup)
    fx(sheet, flip, span, start)
    if (multi) {
      const name = document.createElement('span')
      name.className = 'drawCaption'
      name.textContent = motionCard(cards[id])
      piece.append(name)
      fx(name, [{ opacity: 0 }, { opacity: 1, offset: .1 }, { opacity: 1, offset: .89 }, { opacity: 0 }],
        leave - start - 158, start + 166)
    }
    if (move && end) arrivals.set(move, { piece, time: leave + exit })
  })
  return arrivals
}
