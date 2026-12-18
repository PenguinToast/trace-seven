import type { RootPower } from './boardChanges.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { counterIcon } from '../cards/CardTokens.tsx'
import { cancelCardFlip, previousFace } from './motionElements.ts'
import { showBlackout } from './cardBlackout.ts'
import { isAnimatedCard, type CardAnimations } from '../../cardAnimations.ts'
import { playDesign } from './playDesigns.ts'
import { drawAccent } from './playAccent.ts'
import './rootPower.css'

// Circuit starts as the face becomes legible, before the rim fades.
export const rootRevealAt = 145

function play(el: Element, frames: Keyframe[], ms: number, delay = 0) {
  const move = el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'backwards' })
  move.id = 'boardMotion'
  return move
}

function part(layer: Element, name: string) {
  const span = document.createElement('span')
  span.className = name
  layer.append(span)
  return span
}

// Pivot turns both surfaces around the same axis. The card button,
// inspection control and existing advancement tokens never rotate.
function pivot(layer: Element, back: Element, front: Element) {
  const turn = (angle: number, scale = 1) =>
    'perspective(1100px) rotateY(' + angle + 'deg) scale(' + scale + ')'
  const edge = 115
  play(back, [
    { transform: turn(0), opacity: 1, easing: 'ease-in' },
    { transform: turn(-90, 1.038), opacity: 1 },
  ], edge)
  const reveal = play(front, [
    { transform: turn(90, 1.038), easing: 'cubic-bezier(.17,.74,.41,1)' },
    { transform: turn(-5, 1.02), offset: .72, easing: 'ease-in-out' },
    { transform: turn(0) },
  ], 179, edge)
  play(part(layer, 'pivotGlint'), [
    { opacity: 0, backgroundPosition: '100% 0' },
    { opacity: .85, offset: .42 },
    { opacity: 0, backgroundPosition: '0% 0' },
  ], 155, rootRevealAt)
  return reveal
}

// Keep the seam horizontal on screen. Ice is already rotated 90°, so
// its illuminated edges move along the card's local X axis.
export function unlock(layer: Element, back: Element, hadEye: boolean, area: 'root' | 'ice') {
  const sideways = area === 'ice'
  const down = (distance: string) => sideways ? distance + ' 0' : '0 ' + distance
  const seam = (top: number, bottom: number) => sideways
    ? `polygon(0 0,0 100%,${top}% 100%,${top}% 0,${bottom}% 0,${bottom}% 100%,100% 100%,100% 0)`
    : `polygon(0 0,100% 0,100% ${top}%,0 ${top}%,0 ${bottom}%,100% ${bottom}%,100% 100%,0 100%)`
  const easing = 'cubic-bezier(.23,.83,.36,1)'
  const opening = play(back, [
    { clipPath: seam(50, 50), opacity: 1, easing },
    { clipPath: seam(0, 100), opacity: 1 },
  ], 228, 44)
  for (const direction of [-1, 1]) {
    const beam = part(layer, 'unlockBeam')
    play(beam, [
      { scale: sideways ? '1 0' : '0 1', opacity: 0 }, { scale: '1 1', opacity: 1, offset: .16 },
      { opacity: 1, offset: .72 }, { opacity: 0 },
    ], 272)
    play(beam, [{ translate: '0 0', easing }, { translate: down(direction * 50 + '%') }], 228, 44)
  }
  if (hadEye) {
    const eye = part(layer, 'token unlockEye')
    eye.dataset.stat = 'facedown'
    eye.append(counterIcon('facedown'))
    play(eye, [{ opacity: 1, scale: 1 }, { opacity: 0, translate: down('9px'), scale: .55 }], 118)
  }
  return opening
}

export function showRootPower(card: Element, { from, viewer, rezzedId }: RootPower, cardArt: Artwork, choices?: CardAnimations) {
  const front = card.querySelector(':scope > :is(.cardart, .cardback)')
  if (!front) return
  // The Runner's newly mounted image can already have a generic flip.
  cancelCardFlip(front)
  if (from.rezzed) return showBlackout(card, front, from, cardArt, 'root')

  const layer = document.createElement('span')
  layer.className = 'rootPower'
  layer.setAttribute('aria-hidden', 'true')
  front.after(layer)
  // The chosen perspective determines the motion. The previous projection
  // determines the surface, including in full-information replays.
  const back = previousFace('corp', from, cardArt)
  layer.append(back)
  const moves: Animation[] = []
  if (viewer === 'corp') unlock(layer, back, !!from.facedown, 'root')
  else moves.push(pivot(layer, back, front))
  for (const token of card.querySelectorAll<HTMLElement>(':scope > .tokens > [data-stat]')) {
    if (from.counters?.[token.dataset.stat!]) continue
    moves.push(play(token, [{ opacity: 0, scale: .85 }, { opacity: 1, scale: 1 }], 84, rootRevealAt + 24))
  }
  const rim = play(part(layer, 'rootPowerRim'), [
    { opacity: 0 }, { opacity: .88, offset: .28 }, { opacity: 0 },
  ], viewer === 'corp' ? 460 : 361, viewer === 'corp' ? 0 : rootRevealAt)
  // Inset designs travel with the real card, including when the mat pans.
  // The last sprite owns cleanup after the ordinary rim has faded.
  let end = rim
  if (choices && rezzedId && isAnimatedCard(rezzedId)) {
    const accent = playDesign(rezzedId, choices[rezzedId])
    if (accent?.inset) drawAccent(accent, layer, (el, frames, ms, delay) => {
      moves.push(end)
      return end = play(el, frames, ms, delay)
    })
  }
  const clear = () => {
    for (const move of moves) move.cancel()
    layer.remove()
  }
  end.addEventListener('finish', clear)
  end.addEventListener('cancel', clear)
  return end
}
