import type { View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { visibleBox } from './motionElements.ts'
import { prepareFlight, clearFlight } from './motionLifecycle.ts'
import { objectiveAdvance } from './objectiveProgress.ts'
import { runLight } from './runLight.ts'
import { settledCenter } from './glide.ts'

function advanceRoute(current: Element | null) {
  const moves: Animation[] = []
  if (!current || !visibleBox(current)) return moves
  const link = current.querySelector('.routeLink')
  const stop = current.querySelector('.routeStop')
  const check = current.previousElementSibling?.querySelector('svg')
  if (check) moves.push(check.animate([{ scale: .4 }, { scale: 1.25, offset: .6 }, { scale: 1 }],
    { duration: duration(235), easing: 'ease-out' }))
  if (link) moves.push(link.animate([{ scale: '0 1' }, { scale: '1 1' }],
    { duration: duration(248), easing: 'ease-out' }))
  if (stop) moves.push(stop.animate([{ scale: 1 }, { scale: 1.09, offset: .42 }, { scale: 1 }],
    { delay: duration(156), duration: duration(250) }))
  return moves
}

// Only the goal marker moves. The successful run still belongs to the
// breached server, even when two routes point in opposite directions.
export function animateObjective(table: Element, before: View, after: View) {
  const step = objectiveAdvance(before, after)
  if (!step) return
  const title = (id: string) => table.querySelector('.site[data-site="' + CSS.escape(id) + '"] .sitename')
  const pin = title(step.to)?.querySelector<HTMLElement>('.objectivePin')
  if (!pin) return
  const source = step.from && title(step.from)
  const current = table.querySelector('.objectiveRoute [data-step=current]')
  return prepareFlight(pin, () => {
    const end = visibleBox(pin)
    const origin = end && source && visibleBox(source)
    const moves = advanceRoute(current)
    if (!end) return clearFlight([], moves)
    const { x, y } = settledCenter(pin, end)
    const light = runLight('objectiveHandoff')
    light.moves.push(...moves)
    if (origin && source) {
      const start = settledCenter(source, origin)
      const left = start.x - origin.width / 2
      const lift = (after.side === 'corp' ? -1 : 1) * Math.min(50, Math.abs(x - left) * .35)
      light.streak(`M${left} ${start.y} C${left} ${start.y + lift},${x} ${y + lift},${x} ${y}`, 490, 0, true)
      light.moves.push(pin.animate([{ opacity: 0 }, { opacity: 0 }, { opacity: 1 }], { duration: duration(327) }))
    }
    light.ring(x, y, origin ? 264 : 0, 311, 6)
    return light.finish()
  })
}
