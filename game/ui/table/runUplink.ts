import type { RunStart, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll, prepareFlight } from './motionLifecycle.ts'
import { runCard, runLight, runnerBox, serverFrame } from './runLight.ts'
import { animateDetour } from './runDetour.ts'
import { type Curve, runCurve, runTrail } from './runTrail.ts'

// In a direct run the event arrives at the ribbon as the signal leaves it.
export const relayArrival = 265

export function relayBox(table: Element, uid?: string) {
  if (uid) return visibleBox(table.querySelector('[data-run-source="' + CSS.escape(uid) + '"] .relayArt'))
}

function origin(table: Element, start: RunStart) {
  const card = runCard(table, start.sourceUid)
  if (card) return card.box
  // The exact installed copy takes precedence. Events and cards that
  // left play or scrolled offscreen can launch from the ribbon instead.
  const relay = relayBox(table, start.sourceUid)
  if (relay) return relay
  const play = start.sourceUid && table.querySelector<HTMLElement>(
    '.flash:is([data-compact],[data-relay])[data-play-uid="' + CSS.escape(start.sourceUid) + '"]')
  if (play && play.dataset.relay) return new DOMRect(play.offsetLeft, play.offsetTop, 0, 0)
  return (play && visibleBox(play)) || runnerBox(table)
}

// An event can start a run and bypass the first ice in one decision.
// Land Uplink at the approach stop, then take the marker around the ice.
export function animateRunStep(viewer: Side, start?: RunStart, bypassed?: string) {
  const rail = document.querySelector<HTMLElement>('.site.invasion .runTracer')
  if (!rail) return
  const site = rail.parentElement!
  const schedule = bypassed ? prepareFlight : afterBoardScroll
  return schedule(rail, () => {
    if (!start) return bypassed ? animateDetour(rail, bypassed) : undefined
    const table = site.closest('.table')
    const target = rail.querySelector<HTMLElement>(bypassed ? 'b:has(+ [data-current])' : '[data-current]')
    if (!table || !site.offsetParent || !target) return
    const { left: x, top, right } = serverFrame(site)
    const y = top + target.offsetTop
    // On short landscape boards the approach stop may be just offscreen
    // while the bypassed ice and the landing stop are still in view.
    if (!visibleBox(target, new DOMRect(x - 1, y - 1, 2, 2)))
      return bypassed ? animateDetour(rail, bypassed) : undefined
    const from = origin(table, start)
    const arriving = table.querySelector<HTMLElement>('.flash[data-relay]')?.dataset
    const launch = arriving?.playUid && arriving.playUid === start.sourceUid ? relayArrival + Number(arriving.relay) : 0

    let curve: Curve | undefined
    if (from) {
      const sx = midX(from), sy = midY(from)
      const bend = viewer === 'corp' ? -8 : 8
      const dy = (y - sy) / 3
      curve = [sx, sy, sy + dy + bend, y - dy + bend, x, y]
    }
    const delay = from ? launch + 225 : 0
    let stop = curve && runTrail(curve, table, 425, launch, right)
    if (!stop) {
      const { path, ring, streak, moves, finish } = runLight('runUplink')
      if (curve) {
        ring(curve[0], curve[1], launch, 178)
        streak(runCurve(curve), 425, launch)
      }
      const impact = { delay: duration(delay), duration: duration(200), easing: 'ease-out' }
      ring(x, y, delay, 200)
      const sweep = path(`M${x} ${y}H${right}`, 1.7, true)
      sweep.style.strokeDasharray = '100 102'
      moves.push(sweep.animate([{ strokeDashoffset: 100, opacity: 1 }, { strokeDashoffset: 0, opacity: 0 }], impact))
      stop = finish()
    }
    const detour = bypassed && animateDetour(rail, bypassed, delay)
    return () => {
      stop()
      if (detour) detour()
    }
  })
}
