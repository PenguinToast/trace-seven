import { type Artwork } from '../cards/artwork.ts'
import type { View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { showStrength, turnFace } from './faceTurn.ts'
import { previousFace } from './motionElements.ts'
import { onMotionEnd } from './motionLifecycle.ts'
import { showBlackout } from './cardBlackout.ts'
import { unlock } from './rootPower.ts'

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
  onMotionEnd(glow, () => halo.remove())
  moves.push(glow)
}

function unlockIce(front: Element, back: Element, hadEye: boolean) {
  const layer = document.createElement('span')
  layer.className = 'iceUnlock'
  layer.setAttribute('aria-hidden', 'true')
  layer.append(back)
  front.after(layer)
  const opening = unlock(layer, back, hadEye, 'ice')
  onMotionEnd(opening, () => layer.remove())
  return opening
}

export function animateIceFaces(previous: View, current: View, moves: Animation[], cardArt: Artwork) {
  const before = new Map(previous.servers.flatMap(site => site.ice).map(f => [f.uid, f]))
  for (const site of current.servers) {
    for (const ice of site.ice) {
      const old = before.get(ice.uid)
      if (!!ice.rezzed === !!old?.rezzed) continue
      const el = document.querySelector('.arena .icebank .face[data-uid="' + CSS.escape(ice.uid) + '"]')
      const surface = el?.querySelector(':scope > :is(.cardart, .cardback):not(.faceReverse)')
      if (!el || !surface) continue
      if (!ice.rezzed) {
        if (old?.id) moves.push(showBlackout(el, surface, old, cardArt, 'ice'))
        continue
      }
      // Ice installed rezzed enters faceup with the regular install motion.
      if (old) {
        const back = previousFace('corp', old, cardArt)
        if (current.side === 'corp') {
          moves.push(unlockIce(surface, back, !!old.facedown))
          showStrength(el, moves)
        } else turnFace(surface, back, 'X', moves)
      }
      animateHalo(el, 'var(--ember)', 155, moves)
    }
  }
}
