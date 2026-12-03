import type { RunStart, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, midX, midY, visibleBox } from './motionElements.ts'
import { runLight, runnerBox, serverFrame } from './runLight.ts'

// In a direct run the event arrives at the ribbon as the signal leaves it.
export const relayArrival = 265

export function relayBox(table: Element, uid?: string) {
  if (uid) return visibleBox(table.querySelector('[data-run-source="' + CSS.escape(uid) + '"] .relayArt'))
}

function origin(table: Element, start: RunStart) {
  const card = start.sourceUid && table.querySelector(
    ':is(.arena, .pilot) [data-uid="' + CSS.escape(start.sourceUid) + '"]')
  if (card) {
    const box = visibleBox(card.querySelector('.avatar')) ?? visibleBox(card)
    if (box) return box
  }
  // The exact installed copy takes precedence. Events and cards that
  // left play or scrolled offscreen can launch from the ribbon instead.
  const relay = relayBox(table, start.sourceUid)
  if (relay) return relay
  const play = start.sourceId && table.querySelector(
    '.flash[data-compact][data-play-id="' + CSS.escape(start.sourceId) + '"]')
  return (play && visibleBox(play)) || runnerBox(table)
}

// The marker is already at the real position. Only the light travels.
// Wait for the table to reveal the right server before measuring endpoints.
export function animateRunStart(start: RunStart, viewer: Side) {
  const site = document.querySelector<HTMLElement>('.site[data-site="' + CSS.escape(start.server) + '"]')
  if (!site) return
  return afterBoardScroll(site, () => {
    const table = site.closest('.table')
    const target = site.querySelector<HTMLElement>('.runTracer [data-current]')
    if (!table || !site.offsetParent || !target) return
    const { left: x, top, right } = serverFrame(site)
    const y = top + target.offsetTop
    if (!visibleBox(target, new DOMRect(x - 1, y - 1, 2, 2))) return
    const from = origin(table, start)
    const { path, ring, streak, moves, finish } = runLight('runUplink')
    const arriving = table.querySelector<HTMLElement>('.flash[data-relay]')?.dataset.playUid
    const launch = arriving && arriving === start.sourceUid ? relayArrival : 0

    if (from) {
      const sx = midX(from), sy = midY(from)
      const bend = viewer === 'corp' ? -8 : 8
      const dy = (y - sy) / 3
      const curve = `M${sx} ${sy} C${sx} ${sy + dy + bend},${x} ${y - dy + bend},${x} ${y}`
      ring(sx, sy, launch, 178)
      streak(curve, 425, launch)
    }

    const delay = from ? launch + 225 : 0
    const impact = { delay: duration(delay), duration: duration(200), easing: 'ease-out' }
    ring(x, y, delay, 200)
    const sweep = path(`M${x} ${y}H${right}`, 1.7, true)
    sweep.style.strokeDasharray = '100 102'
    moves.push(sweep.animate([{ strokeDashoffset: 100, opacity: 1 }, { strokeDashoffset: 0, opacity: 0 }], impact))
    return finish()
  })
}
