import { type Artwork } from '../cards/artwork.ts'
import type { Face, Side, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { hostedRows } from './HostedCards.tsx'
import { afterBoardScroll, clearOnInteraction, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import { smallCard } from './pileAnchor.ts'
import { settledCenter } from './glide.ts'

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

export function hostArrivals(before: View, after: View, cardArt: Artwork, from: (uid: string) => DOMRect | undefined) {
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
    const stop = afterBoardScroll(tab, () => dock(tab, row.face, side, cardArt, origin))
    if (stop) stops.push(stop)
  }
  return stops
}

function dock(tab: HTMLElement, face: Face, side: Side, cardArt: Artwork, origin?: DOMRect) {
  const tuck = tab.dataset.kind === 'tuck'
  const rig = tuck && tab.closest<HTMLElement>('.rig')
  const wrap = tab.parentElement!
  const end = tab.getBoundingClientRect()
  // The first tuck nudges every card down. Aim at its resting position
  // even while the row is gliding or the player has just scrolled it.
  if (rig && wrap.offsetParent === rig) {
    const mat = rig.getBoundingClientRect()
    const center = settledCenter(rig, mat)
    end.x = center.x - mat.width / 2 + wrap.offsetLeft + tab.offsetLeft - rig.scrollLeft
    end.y = center.y - mat.height / 2 + wrap.offsetTop + tab.offsetTop - rig.scrollTop
    end.width = tab.offsetWidth
    end.height = tab.offsetHeight
  } else {
    const center = settledCenter(tab, end)
    end.x = center.x - end.width / 2
    end.y = center.y - end.height / 2
  }
  if (!visibleBox(tab, end)) return
  const table = tab.closest('.table')!
  const layer = document.createElement('div')
  layer.className = 'installFlight hostFlight ' + side
  layer.setAttribute('aria-hidden', 'true')
  const tile = previousFace(side, face, cardArt)
  const x = midX(end), y = midY(end)
  const width = tuck ? end.width : Math.min(106, end.width * 2.4)
  const height = width / .715
  Object.assign(tile.style, { width: width + 'px', height: height + 'px' })
  layer.append(tile)
  table.append(layer)
  const moves: Animation[] = []
  function animate(el: Element, frames: Keyframe[], ms: number, delay = 0, easing = 'ease-out') {
    moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), easing, fill: 'backwards' }))
  }
  const pose = (a: number, b: number, scale = 1, degrees = 0) =>
    `translate(${a}px, ${b}px) translate(-50%, -50%) rotate(${degrees}deg) scale(${scale})`
  // A concealed hand slot can change handles. Only fly in from a
  // known source, otherwise reveal the seat-visible tile locally.
  const start = origin && visibleBox(table, origin)
  const takeoff = start ? { transform: pose(midX(start), midY(start), Math.min(2.2, start.width / width), 5), opacity: 1 }
    : { transform: pose(x, y - 16, .8), opacity: 0 }
  if (tuck) {
    // Slide the bottom of the incoming card behind the lip of the host.
    // Clip the flying copy so it can cross the hand and rig scrollports.
    const host = tab.previousElementSibling!
    const sign = start && midX(start) < x ? -1 : 1
    animate(host, [{}, { translate: -5 * sign + 'px 6px', rotate: -3 * sign + 'deg', offset: .46 },
      { translate: '0 2px', rotate: sign + 'deg', offset: .81 }, {}], 530, 0, 'ease-in-out')
    animate(tile, [
      takeoff,
      { transform: pose(x + sign * width * .6, y + height * .25, 1.07, 10 * sign), opacity: 1, offset: .4 },
      { transform: pose(x + 7 * sign, y - 3, 1.02, -3 * sign), opacity: 1, offset: .65 },
      { transform: pose(x, end.top + height / 2), opacity: 1 },
    ], 535, 0, 'cubic-bezier(.35,.08,.24,1)')
    animate(tile, [{ clipPath: 'inset(0 0 0% 0)' },
      { clipPath: 'inset(0 0 ' + 100 * (1 - end.height / height) + '% 0)' }], 248, 287, 'ease-in-out')
    animate(tab, [{ opacity: 0 }, { opacity: 1 }], 55, 480)
  } else {
    if (start) {
      const svg = document.createElementNS(svgNS, 'svg')
      layer.prepend(svg)
      trace(svg, moves, `M${midX(start)} ${midY(start)} Q${x - 28} ${(midY(start) + y) / 2} ${x} ${y}`, 22, 375)
    }
    animate(tile, [takeoff,
      { transform: pose(x - 28, y + 44, 1.04, -4), opacity: 1, offset: .49 },
      { transform: pose(x - 18, y + 31, .98), opacity: 1, offset: .66 },
      { transform: pose(x, y + .17 * end.width, .83 * end.width / width), opacity: .25 },
    ], 477, 0, 'cubic-bezier(.22,.6,.28,1)')
    animate(tile, [{ clipPath: 'inset(0% round 5%)' }, { clipPath: 'inset(14% 19% 42% 19% round 50%)' }], 156, 321)
    animate(tab, [{ opacity: 0, scale: .45 }, { opacity: 1, scale: 1.12, offset: .68 }, { scale: 1 }], 200, 353)
    const label = tab.querySelector('.hostName')
    if (label) animate(label, [{ clipPath: 'inset(0 0 0 100%)' }, { clipPath: 'inset(0)' }], 138, 453)
  }
  animate(tab, [{}, { boxShadow: '0 0 0 2px white, 0 0 17px #73f5d7', offset: .26 }, {}],
    232, tuck ? 482 : 387)
  for (const move of moves) move.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    layer.remove()
    for (const move of moves) move.cancel()
  }, tab)
}
