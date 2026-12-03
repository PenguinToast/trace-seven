import { type Artwork } from '../cards/artwork.ts'
import type { Face, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { previousFace } from './motionElements.ts'
import { showBlackout } from './cardBlackout.ts'

export function animateHalo(el: Element, color: string, delay: number, moves: Animation[]) {
  const halo = document.createElement('span')
  halo.className = 'iceHalo'
  halo.style.color = color
  halo.setAttribute('aria-hidden', 'true')
  el.append(halo)
  const glow = halo.animate([
    { opacity: 0, scale: 1 },
    { opacity: 0.85, scale: 1, offset: 0.2 },
    { opacity: 0, scale: 1.12 },
  ], { duration: duration(250), delay: duration(delay), easing: 'ease-out' })
  glow.onfinish = glow.oncancel = () => halo.remove()
  moves.push(glow)
}

function flip(el: Element, front: Element, old: Face, moves: Animation[], cardArt: Artwork) {
  const back = previousFace('corp', old, cardArt)
  back.classList.add('iceReverse')
  back.setAttribute('aria-hidden', 'true')
  front.after(back)

  // The button is already sideways. Turn its art about the local X
  // axis to flip left to right without moving the hitbox or counters.
  const turn = (angle: number) => 'perspective(600px) rotateX(' + angle + 'deg)'
  const away = back.animate([
    { opacity: 1, transform: turn(0) },
    { opacity: 1, transform: turn(-90) },
  ], { duration: duration(85), easing: 'ease-in' })
  const reveal = front.animate([
    { transform: turn(90) },
    { transform: turn(-5), offset: 0.73 },
    { transform: turn(0) },
  ], { delay: duration(85), duration: duration(155), easing: 'ease-out', fill: 'backwards' })
  reveal.onfinish = reveal.oncancel = () => back.remove()
  moves.push(away, reveal)
  const strength = el.querySelector('.tokens [data-stat="strength"]')
  if (strength) moves.push(strength.animate([
    { opacity: 0, scale: 0.9 }, { opacity: 1, scale: 1 },
  ], { delay: duration(116), duration: duration(100), easing: 'ease-out', fill: 'backwards' }))
}

export function animateIceFaces(previous: View, current: View, moves: Animation[], cardArt: Artwork) {
  const before = new Map(previous.servers.flatMap(site => site.ice).map(f => [f.uid, f]))
  for (const site of current.servers) {
    for (const ice of site.ice) {
      const old = before.get(ice.uid)
      if (!!ice.rezzed === !!old?.rezzed) continue
      const el = document.querySelector('.arena .icebank .face[data-uid="' + CSS.escape(ice.uid) + '"]')
      const surface = el?.querySelector(':scope > :is(.cardart, .cardback):not(.iceReverse)')
      if (!el || !surface) continue
      if (!ice.rezzed) {
        if (old?.id) moves.push(showBlackout(el, surface, old, cardArt, 'ice'))
        continue
      }
      // Ice installed rezzed enters faceup with the regular install motion.
      if (old) flip(el, surface, old, moves, cardArt)
      animateHalo(el, 'var(--ember)', 155, moves)
    }
  }
}
