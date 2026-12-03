import { duration } from '../animationSpeed.ts'
import { runLight } from './runLight.ts'

// The marker keeps its normal timing. Intercept a stop on its way past
// the ice, or shield it in place for a prevented encounter ability.
export function animateIntercept(site: Element, passed: boolean) {
  const rail = site.querySelector<HTMLElement>('.runTracer')
  if (!rail) return
  const to = parseFloat(rail.style.getPropertyValue('--marker-y'))
  if (!Number.isFinite(to)) return
  const previous = passed && rail.querySelector<HTMLElement>('b:has(+ b[data-current])')
  const y = previous ? to + (parseFloat(previous.style.top) - to) * .35 : to
  const width = Math.min(104, site.clientWidth * .73)
  const radius = Math.min(34, width * .35)
  const hit = Math.min(20, radius * .7)
  const { moves, path, ring, finish } = runLight('runIntercept', rail)
  const incoming = path(`M${width} ${y}H${hit}`, 3)
  incoming.style.stroke = '#ff9371'
  moves.push(incoming.animate([
    { opacity: 0, strokeDasharray: '0 101' },
    { opacity: 1, strokeDasharray: '100 101', offset: .48 },
    { opacity: 0, strokeDasharray: '100 101', strokeDashoffset: -100 },
  ], { duration: duration(181) }))

  for (const inset of [0, 5]) {
    const x = hit - inset, r = radius - inset
    const arc = path(`M0 ${y - r} Q${x} ${y - r * .49} ${x} ${y} T0 ${y + r}`, inset ? 5 : 2, !inset)
    if (inset) arc.style.fill = '#52fad53b'
    moves.push(arc.animate([
      { opacity: 0, scale: '.4 .2' }, { opacity: 1, scale: '1 1', offset: .19 },
      { opacity: inset ? .58 : 1, scale: '1.08 1.06', offset: .37 },
      { opacity: 0, scale: '.8 1.14' },
    ], { duration: duration(365) }))
  }
  for (const slope of [-1.3, -.45, .45, 1.3]) {
    const reach = Math.abs(slope) > 1 ? radius : width * .58
    const shard = path(`M${hit} ${y}l${reach} ${reach * slope}`, 2)
    shard.style.stroke = '#ffb780'
    shard.style.strokeDasharray = '27 102'
    moves.push(shard.animate([
      { strokeDashoffset: 0, opacity: 1 }, { strokeDashoffset: -85, opacity: 0 },
    ], { delay: duration(83), duration: duration(243), easing: 'ease-out' }))
  }
  ring(0, to, 125, 302, 9)
  return finish()
}
