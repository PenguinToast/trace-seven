import type { Face, Side, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { hostedRows } from './HostedCards.tsx'
import { afterBoardScroll, clearOnInteraction, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { smallCard } from './pileAnchor.ts'

// A nested card has no separate slot on the mat. Its install or
// trash flight starts at the contents tab on the outermost host.
export function hostedPositions(positions: Map<string, DOMRect>) {
  for (const tab of document.querySelectorAll<HTMLElement>('.arena .hostTab')) {
    const box = smallCard(tab.getBoundingClientRect())
    for (const uid of tab.dataset.hosting!.split(' ')) positions.set(uid, box)
  }
}

function parents(v: View) {
  return [...v.rig, ...v.servers.flatMap(s => [...s.root, ...s.ice])].filter(f => f.hosted?.length)
}

export function hostArrivals(before: View, after: View, from: (uid: string) => DOMRect | undefined) {
  const next = parents(after)
  if (!next.length) return []
  const previous = new Map(parents(before).flatMap(root =>
    hostedRows(root).map(row => [row.face.uid, row.parent.uid] as const)))
  const stops: (() => void)[] = []
  for (const root of next) {
    // One flight per tab, even if an effect hosts a whole group. All
    // of the cards are already inspectable and in Recent changes.
    const row = hostedRows(root).findLast(r => previous.get(r.face.uid) !== r.parent.uid)
    if (!row) continue
    const tab = document.querySelector<HTMLElement>('.arena .face[data-uid="' + CSS.escape(root.uid) + '"] ~ .hostTab')
    if (!tab) continue
    const origin = from(row.face.uid)
    const side = row.face.id ? cards[row.face.id].side : 'runner'
    const stop = afterBoardScroll(tab, () => dock(tab, row.face, side, origin))
    if (stop) stops.push(stop)
  }
  return stops
}

function dock(tab: HTMLElement, face: Face, side: Side, origin?: DOMRect) {
  const end = visibleBox(tab)
  if (!end) return
  const table = tab.closest('.table')!
  const layer = document.createElement('div')
  layer.className = 'installFlight hostFlight ' + side
  layer.setAttribute('aria-hidden', 'true')
  const tile = previousFace(side, face)
  const x = midX(end), y = midY(end)
  const height = Math.min(122, Math.max(76, tab.parentElement!.offsetHeight))
  Object.assign(tile.style, { width: height * .715 + 'px', height: height + 'px' })
  layer.append(tile)
  table.append(layer)
  const pose = (a: number, b: number, scale: number) =>
    `translate(${a}px, ${b}px) translate(-50%, -50%) scale(${scale})`
  // A concealed hand slot can change handles. Arrive locally in
  // that case, using only the new seat-visible artwork or sleeve.
  const lift = Math.max(height / 2, y - 16)
  const start = origin && visibleBox(table, origin)
  const flight = tile.animate([
    { transform: start ? pose(midX(start), midY(start), 1) : pose(x, lift - 12, .8), opacity: start ? 1 : 0 },
    { transform: pose(x, lift, 1), opacity: 1, offset: .48 },
    { transform: pose(x, lift, 1), opacity: 1, offset: .66 },
    { transform: pose(x, y, .18), opacity: 0 },
  ], { duration: duration(530), easing: 'ease-out' })
  const pulse = tab.animate([{}, { boxShadow: '0 0 0 2px white, 0 0 16px #adbeef', offset: .32 }, {}],
    { delay: duration(380), duration: duration(260) })
  flight.id = pulse.id = 'boardMotion'
  return clearOnInteraction(pulse, () => { layer.remove(); flight.cancel(); pulse.cancel() }, tab)
}
