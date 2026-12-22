import { duration } from '../animationSpeed.ts'
import { beam } from './beam.ts'
import { gliding } from './glide.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll, appendEffect, clearFlight } from './motionLifecycle.ts'
import type { EncounterBranch } from './runRoute.ts'
import { encounterTarget } from './runTether.ts'

// Branch sideways from the rail. Unlike a redirect, neither the arrow
// nor its track leaves the attacked server. Retrace the bend on return.
export function animateBranch(table: HTMLElement, { ice, direction }: EncounterBranch) {
  const marker = table.querySelector<HTMLElement>('.site .runMarker')
  const card = ice ? encounterTarget(ice) : null
  if (!marker) return
  const anchors = card ? [marker, card] : [marker]
  return afterBoardScroll(anchors, () => {
    if (table.hasAttribute('data-seek') || document.querySelector('dialog[open]')) return
    const rail = visibleBox(marker), face = visibleBox(card)
    const destination = direction === 'out' ? face : rail
    if (!destination) return
    const points: [number, number][] = []
    if (rail && face) {
      const x = midX(rail), y = midY(rail), tx = midX(face), ty = midY(face)
      const bend = Math.sign(tx - x) * Math.min(Math.abs(tx - x) * .65, Math.abs(ty - y))
      points.push([x, y], [tx - bend, y], [tx, ty])
      if (direction === 'back') points.reverse()
    }
    // If following play scrolled the source away, only light the actual
    // destination. Never aim at another copy or a hidden central slot.
    const moves: Animation[] = []
    const layer = beam('runBranch', moves, points, 0, 415)
    layer.dataset.direction = direction
    const ring = document.createElement('i')
    ring.className = 'branchRing'
    ring.style.left = midX(destination) + 'px'
    ring.style.top = midY(destination) + 'px'
    layer.append(ring)
    moves.push(ring.animate([{ scale: .38, opacity: 1 }, { scale: 1, opacity: 0 }],
      { delay: duration(points.length ? 225 : 0), duration: duration(305), easing: 'ease-out' }))
    appendEffect(table, layer)
    return clearFlight(layer, moves, ...anchors)
  }, {
    cancelOnReframe: true,
    ready: () => !anchors.some(gliding) && !marker.getAnimations().some(m => m.playState === 'running'),
  })
}
