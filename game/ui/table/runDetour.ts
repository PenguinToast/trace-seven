import { msg } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import { duration } from '../animationSpeed.ts'
import { runLight } from './runLight.ts'

// Use the rail's own stops, including the short gaps between stacked ice.
// The whole path stays attached to the server while its row settles.
export function animateDetour(rail: HTMLElement, uid: string, delay = 0) {
  const ice = rail.parentElement!.querySelector('.icebank .face[data-uid="' + CSS.escape(uid) + '"]')
  const marker = rail.querySelector('.runMarker')
  const from = parseFloat(rail.style.getPropertyValue('--from-y'))
  const to = parseFloat(rail.style.getPropertyValue('--marker-y'))
  const dy = to - from
  if (!ice || !marker || !dy) return
  const room = rail.getBoundingClientRect().left - rail.closest('.serverrow')!.getBoundingClientRect().left - 13
  const width = Math.min(40, Math.max(14, Math.abs(dy) * .27))
  // On a flush left edge take the inside lane instead of clipping the marker.
  const x = room >= 10 ? -Math.min(width, room) : 12
  const y = (t: number) => from + dy * t
  const curve = `M0 ${from} C0 ${y(.16)} ${x} ${y(.10)} ${x} ${y(.37)} V${y(.63)} C${x} ${y(.9)} 0 ${y(.84)} 0 ${to}`
  const { svg, moves, path, ring, finish } = runLight('runDetour', rail)
  const travel = { duration: duration(346), delay: duration(delay), easing: 'cubic-bezier(.32,.03,.2,1)' }
  const trail = path(curve, 3)
  for (const line of [trail, path(curve, 1.6, true)]) {
    line.style.strokeDasharray = '100 110'
    moves.push(line.animate([
      { strokeDashoffset: 100, opacity: 0 }, { opacity: 1, offset: .12 }, { strokeDashoffset: 0, opacity: 1 },
    ], { ...travel, fill: 'forwards' }))
  }
  // Sample once. Only transforms on the live marker change during flight.
  const length = trail.getTotalLength()
  const frames = Array.from({ length: 25 }, (_, i) => {
    const p = trail.getPointAtLength(length * i / 24)
    return { transform: `translate(-50%, -50%) translate(${p.x}px, ${p.y}px)` }
  })
  moves.push(marker.animate(frames, { ...travel, fill: 'backwards' }))
  rail.style.setProperty('--detour-arrival', duration(delay + 311) + 'ms')
  ring(0, to, delay + 311, 240, 7)
  moves.push(svg.animate([{ opacity: 1 }, { opacity: 0 }],
    { delay: duration(delay + 360), duration: duration(275), easing: 'ease-out', fill: 'forwards' }))

  const label = document.createElement('span')
  label.className = 'bypassCaption'
  label.setAttribute('aria-hidden', 'true')
  label.textContent = motionText(msg('Bypassed'))
  ice.append(label)
  moves.push(label.animate([
    { opacity: 0, scale: .85 }, { opacity: 1, scale: 1.06, offset: .15 }, { scale: 1, offset: .31 },
    { opacity: 1, scale: 1, offset: .78 }, { opacity: 0, scale: .97 },
  ], { delay: duration(delay + 97), duration: duration(590) }))
  const stop = finish(() => {
    label.remove()
    rail.style.removeProperty('--detour-arrival')
  })
  return () => {
    if (!svg.isConnected || !marker.isConnected || rail.closest('.still, [data-seek]')) return stop()
    // The Runner can approach the server mid-bypass. Ease the same
    // marker from its painted position to the rail's new stop.
    const { transform } = getComputedStyle(marker)
    stop()
    marker.animate([{ transform }, {}], { duration: duration(195), easing: 'ease-out', id: 'boardMotion' })
  }
}
