import { type Artwork } from '../cards/artwork.ts'
import type { Face, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { previousFace } from './motionElements.ts'
import './iceBlackout.css'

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

// Collapse only the previously visible art. The live card underneath already
// has this seat's correct sleeve or striped face, counters and next actions.
function blackout(el: Element, surface: Element, old: Face, moves: Animation[], cardArt: Artwork) {
  const layer = document.createElement('span')
  layer.className = 'iceBlackout'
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
  caption.textContent = 'Derezzed'

  if (old.strength !== undefined) {
    const shield = part('blackoutStrength')
    const token = document.createElement('span')
    token.className = 'token'
    token.dataset.stat = 'strength'
    token.textContent = String(old.strength)
    shield.append(token)
    moves.push(shield.animate([{ opacity: 1, scale: 1 }, { opacity: 0, scale: .74 }], { duration: duration(78) }))
  }

  // The button is rotated 90 degrees, so its local X is vertical on screen.
  moves.push(
    scan.animate([{ opacity: 0 }, { opacity: .94, offset: .31 }, { opacity: .48, offset: .68 }, { opacity: 1 }],
      { duration: duration(155) }),
    screen.animate([
      { transform: 'scaleX(1)', opacity: 1 }, { transform: 'scaleX(.99)', offset: .21 },
      { transform: 'scaleX(.015)', opacity: 1, offset: .985 }, { transform: 'scaleX(0)', opacity: 0 },
    ], { duration: duration(160), easing: 'cubic-bezier(.63,0,.91,.53)' }),
    surface.animate([{ opacity: .43, scale: .97 }, { scale: 1 }],
      { delay: duration(127), duration: duration(200), easing: 'ease-out', fill: 'backwards' }),
    beam.animate([
      { opacity: 0, scale: '1 .9' }, { opacity: 1, scale: '1 1', offset: .24 },
      { opacity: .92, scale: '.65 .88', offset: .51 }, { opacity: 0, scale: '.1 0' },
    ], { delay: duration(124), duration: duration(162) }),
    dot.animate([{ opacity: 0, scale: .1 }, { opacity: 1, scale: 1.1, offset: .32 }, { opacity: 0, scale: .1 }],
      { delay: duration(232), duration: duration(122) }),
  )
  const facedown = el.querySelector('.tokens :is([data-stat=facedown], [data-stat=unrezzed])')
  if (facedown) moves.push(facedown.animate([{ opacity: 0 }, { opacity: 1 }],
    { duration: duration(100), delay: duration(130), fill: 'backwards' }))
  const label = caption.animate([
    { opacity: 0, translate: 'calc(-50% + 4px) -50%' }, { opacity: 1, translate: '-50% -50%', offset: .14 },
    { opacity: 1, translate: '-50% -50%', offset: .78 }, { opacity: 0, translate: 'calc(-50% - 3px) -50%' },
  ], { delay: duration(245), duration: duration(600), easing: 'ease-out' })
  label.onfinish = label.oncancel = () => layer.remove()
  moves.push(label)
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
        if (old?.id) blackout(el, surface, old, moves, cardArt)
        continue
      }
      // Ice installed rezzed enters faceup with the regular install motion.
      if (old) flip(el, surface, old, moves, cardArt)
      animateHalo(el, 'var(--ember)', 155, moves)
    }
  }
}
