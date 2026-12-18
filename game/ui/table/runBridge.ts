import type { BreachReplacement, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { boardFlash, midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll, appendEffect } from './motionLifecycle.ts'
import { runCard, runLight, runStop } from './runLight.ts'

export const bridgeLaunch = 190
const travel = 267
export const bridgeArrival = bridgeLaunch + travel

// The Runner remains at the successful server. Send only a light to the
// other root, or to the ability taking the place of the breach.
export function animateBridge(table: HTMLElement, effect: BreachReplacement, viewer: Side, delay: number) {
  const site = (id: string) => table.querySelector<HTMLElement>('.site[data-site="' + CSS.escape(id) + '"]')
  const origin = site(effect.server)
  const destination = effect.target ? site(effect.target) : undefined
  const fromTop = viewer === 'corp'
  function center(server?: HTMLElement | null) {
    if (!server?.offsetParent) return
    const { settled, roots } = runStop(server, fromTop, 0, true)
    return settled(roots.querySelector('.node span') ?? roots) ?? settled(server.querySelector('.sitename')!)
  }
  return afterBoardScroll(destination ?? origin ?? table, () => {
    const source = center(origin)
    const end = effect.target ? center(destination)
      : visibleBox(table.querySelector('[data-run-source="' + CSS.escape(effect.source.uid) + '"] .relayArt'))
        ?? runCard(table, effect.source.uid)?.box
    if (!end) return
    const light = runLight('runBridge')
    // A breach replacement can reveal cards as it draws the route. Keep
    // its viewport coordinates and let the cards cover the moving streak.
    if (table.querySelector('.publicPool')) appendEffect(table, light.svg)
    const x = midX(end), y = midY(end)
    if (source) {
      const a = midX(source), b = midY(source)
      const lift = (fromTop ? 1 : -1) * Math.min(51, Math.abs(x - a) * .36, source.height, end.height)
      const curve = destination
        ? `M${a} ${b} C${a} ${b + lift},${x} ${y + lift},${x} ${y}`
        : `M${a} ${b} Q${x} ${b} ${x} ${y}`
      const thread = light.path(curve, 1.7)
      light.moves.push(thread.animate([
        { strokeDasharray: '0 102', opacity: 0 }, { opacity: .9, offset: .2 },
        { strokeDasharray: '100 102', opacity: .8, offset: .57 },
        { strokeDasharray: '100 102', opacity: 0 },
      ], { delay: duration(delay), duration: duration(575) }))
      light.streak(curve, 510, delay)
    }
    const at = delay + (source ? travel : 0)
    const frame = destination?.querySelector('.siteFrame')
    if (frame) light.moves.push(boardFlash(frame, { style: 'rim', color: '#a3dafe', ms: 364, delay: at, peak: .22 }))
    light.ring(x, y, at, 385, Math.min(end.width * .45, 31))
    return light.finish()
  })
}
