import type { RunRedirect, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { svgNS, visibleBox } from './motionElements.ts'
import { prepareFlight } from './motionLifecycle.ts'
import { runLight, runStop } from './runLight.ts'

export const switchbackTime = 361

// Keep the arrow above intervening servers. It can outlive the real rail
// when an empty server is breached and the run finishes in the same step.
export function animateSwitchback(redirect: RunRedirect, viewer: Side, reached: boolean) {
  const site = (id: string) => document.querySelector<HTMLElement>('.table .site[data-site="' + CSS.escape(id) + '"]')
  const target = site(redirect.server)
  if (!target) return
  const marker = target.querySelector<HTMLElement>('.runMarker')
  return prepareFlight(marker ?? target, () => {
    if (!target.offsetParent) return
    const corp = viewer === 'corp'
    const end = runStop(target, corp, redirect.iceAhead, reached)
    if (!visibleBox(target, new DOMRect(end.x - 1, end.y - 1, 2, 2))) return
    const source = site(redirect.from)
    const light = runLight('runSwitchback')
    const { x, y } = end
    const pulse = () => {
      light.ring(x, y, 0, 275)
      return light.finish()
    }
    const same = redirect.from === redirect.server
    // On empty Archives the board itself might slide as the prompt
    // changes, but Proprionegation hasn't moved the Runner past any ice.
    if (!source?.offsetParent || (same && redirect.fromIceAhead === redirect.iceAhead && !reached)) return pulse()
    const start = runStop(source, corp, redirect.fromIceAhead).current
    const row = target.closest('.serverrow')!.getBoundingClientRect()
    const arena = target.closest('.arena')!.getBoundingClientRect()
    const top = Math.max(row.top, arena.top), bottom = Math.min(row.bottom, arena.bottom)
    // When following the new server scrolls the old one away, enter at
    // the edge of the board instead of flying across the player panels.
    const sx = Math.max(row.left, Math.min(row.right, start.x))
    const sy = Math.max(top, Math.min(bottom, start.y))
    const dx = x - sx, dy = y - sy
    if (Math.hypot(dx, dy) < 8) return pulse()
    const room = corp ? bottom - Math.max(y, sy) : Math.min(y, sy) - top
    const lift = (corp ? 1 : -1) * Math.min(45, Math.abs(dx) * .18, Math.max(0, room - 12))
    const bend = Math.min(42, Math.abs(dy) * .45)
    const arc = same
      ? `M${sx} ${sy} C${sx + bend} ${sy},${x + bend} ${y},${x} ${y}`
      : `M${sx} ${sy} C${sx + dx * .34} ${sy + lift},${x - dx * .21} ${y + lift},${x} ${y}`

    const travel = { duration: duration(switchbackTime), easing: 'cubic-bezier(.33,0,.67,1)' }
    const path = light.path(arc, 3.4)
    for (const line of [path, light.path(arc, 1.4, true)]) {
      line.style.strokeDasharray = '35 110'
      light.moves.push(line.animate([
        { strokeDashoffset: 35, opacity: 0 }, { opacity: 1, offset: .1 },
        { opacity: 1, offset: .9 }, { strokeDashoffset: -65, opacity: 0 },
      ], travel))
    }
    const arrow = document.createElementNS(svgNS, 'g')
    const diamond = light.path('M0 -11L11 0 0 11 -11 0Z', 2)
    diamond.style.fill = 'currentColor'
    diamond.style.stroke = '#10323e'
    const point = light.path('M-5 2L0 -3 5 2', 2.8)
    point.style.stroke = '#04202a'
    arrow.append(diamond, point)
    light.svg.append(arrow)
    const size = (marker?.offsetWidth || 16) / 16
    const length = path.getTotalLength()
    const frames = Array.from({ length: 31 }, (_, i) => {
      const t = i / 30, p = path.getPointAtLength(length * t)
      const peak = Math.sin(Math.PI * t)
      const turn = same ? 165 : Math.sign(dx) * (corp ? -93 : 93)
      const angle = (corp ? 180 : 0) + turn * peak ** .65
      return { opacity: 1, transform: `translate(${p.x}px,${p.y}px) rotate(${angle}deg) scale(${size * (1 + peak * .17)})` }
    })
    light.moves.push(arrow.animate(frames, travel))
    const rail = marker?.closest('.runTracer')
    if (rail) light.moves.push(rail.animate([{ opacity: 0 }, { opacity: 1 }], {
      delay: duration(switchbackTime - 73), duration: duration(73), fill: 'backwards',
    }))
    light.ring(x, y, switchbackTime - 27, 230, 8)
    return light.finish()
  })
}
