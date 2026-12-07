import { msg } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { Face } from '../../types.ts'
import type { Artwork } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import { previousFace } from './motionElements.ts'
import { onMotionEnd } from './motionLifecycle.ts'
import './cardBlackout.css'

// Collapse only the previously visible art. The live card underneath already
// has this seat's correct sleeve or striped face, counters and next actions.
export function showBlackout(el: Element, surface: Element, old: Face, cardArt: Artwork, area: 'ice' | 'root') {
  const moves: Animation[] = []
  const sideways = area === 'ice'
  const layer = document.createElement('span')
  layer.className = sideways ? 'iceBlackout' : 'rootPower rootBlackout'
  layer.setAttribute('aria-hidden', 'true')
  surface.after(layer)
  function part(name: string) {
    const span = document.createElement('span')
    span.className = name
    layer.append(span)
    return span
  }
  const screen = part('blackoutScreen')
  const art = previousFace('corp', old, cardArt)
  art.className = 'blackoutArt'
  const scan = document.createElement('span')
  screen.append(art, scan)
  const beam = part('blackoutBeam')
  const dot = part('blackoutDot')
  const caption = part('blackoutCaption')
  caption.textContent = motionText(msg('Derezzed'))

  if (sideways && old.strength !== undefined) {
    const shield = part('blackoutStrength')
    const token = document.createElement('span')
    token.className = 'token'
    token.dataset.stat = 'strength'
    token.textContent = String(old.strength)
    shield.append(token)
    moves.push(shield.animate([{ opacity: 1, scale: 1 }, { opacity: 0, scale: .74 }], { duration: duration(78) }))
  }

  // Both surfaces collapse to a horizontal line. Ice is rotated 90°.
  const scale = (vertical: number, horizontal = 1) =>
    sideways ? vertical + ' ' + horizontal : horizontal + ' ' + vertical
  moves.push(
    scan.animate([{ opacity: 0 }, { opacity: .94, offset: .31 }, { opacity: .48, offset: .68 }, { opacity: 1 }],
      { duration: duration(155) }),
    screen.animate([
      { scale: scale(1), opacity: 1 }, { scale: scale(.99), offset: .21 },
      { scale: scale(.015), opacity: 1, offset: .985 }, { scale: scale(0), opacity: 0 },
    ], { duration: duration(160), easing: 'cubic-bezier(.63,0,.91,.53)' }),
    surface.animate([{ opacity: .43, scale: .97 }, { scale: 1 }],
      { delay: duration(127), duration: duration(200), easing: 'ease-out', fill: 'backwards' }),
    beam.animate([
      { opacity: 0, scale: scale(1, .9) }, { opacity: 1, scale: scale(1), offset: .24 },
      { opacity: .92, scale: scale(.65, .88), offset: .51 }, { opacity: 0, scale: scale(.1, 0) },
    ], { delay: duration(124), duration: duration(162) }),
    dot.animate([{ opacity: 0, scale: .1 }, { opacity: 1, scale: 1.1, offset: .32 }, { opacity: 0, scale: .1 }],
      { delay: duration(232), duration: duration(122) }),
  )
  const facedown = el.querySelector('.tokens :is([data-stat=facedown], [data-stat=unrezzed])')
  if (facedown) moves.push(facedown.animate([{ opacity: 0 }, { opacity: 1 }],
    { duration: duration(100), delay: duration(130), fill: 'backwards' }))
  const label = caption.animate([
    { opacity: 0, transform: 'translateY(4px)' }, { opacity: 1, transform: 'translateY(0)', offset: .14 },
    { opacity: 1, transform: 'translateY(0)', offset: .78 }, { opacity: 0, transform: 'translateY(-3px)' },
  ], { delay: duration(245), duration: duration(600), easing: 'ease-out' })
  for (const move of moves) move.id = 'boardMotion'
  label.id = 'boardMotion'
  onMotionEnd(label, () => {
    for (const move of moves) move.cancel()
    layer.remove()
  })
  return label
}
