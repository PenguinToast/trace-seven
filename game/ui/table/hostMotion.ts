import { type Artwork } from '../cards/artwork.ts'
import { eventPosition } from '../../engine/eventWindow.ts'
import type { Face, InstallEvent, Side, View } from '../../types.ts'
import { cardFlight } from './cardFlight.ts'
import { hostedOwner, hostedRows, type hostChanges } from './hosted.ts'
import { boardFlash, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import { appendEffect, prepareFlight, trackFlight } from './motionLifecycle.ts'
import { smallCard } from './cardPose.ts'
import { previousHandSlot, type HandSlot } from './handOrigins.ts'
import { holdHand } from './handPickup.ts'
import { exitHand, installPrint, installStart } from './installMotion.ts'
import { settledBox, settledCenter } from './glide.ts'
import { appendFanFlight, captureFanSlot, inHostFan } from './fanOrigins.ts'

const hostSlots = new WeakSet<DOMRect>()

export function rememberHost(positions: Map<string, DOMRect>, tab: Element | null, settled = false) {
  const ids = tab?.getAttribute('data-hosting')
  if (!ids || !tab) return
  const box = smallCard(settled ? settledBox(tab) : tab.getBoundingClientRect())
  hostSlots.add(box)
  for (const uid of ids.split(' ')) positions.set(uid, box)
}

// A nested card has no separate slot on the mat. Its install or
// trash flight starts at the contents tab on the outermost host.
export function hostedPositions(positions: Map<string, DOMRect>, view: View, previous?: Map<string, DOMRect>) {
  // An install can lift a card from its host or hand before the player
  // chooses its destination. Even in replay, keep that exact slot while
  // the same handle is resolving. Never match by title or anonymous back.
  if (previous) for (const seat of [view.corp, view.runner]) for (const face of seat.other) {
    const box = previous.get(face.uid)
    if (box && (hostSlots.has(box) || inHostFan(box) || previousHandSlot(previous, face.uid))) positions.set(face.uid, box)
  }
  for (const tab of document.querySelectorAll('.arena .hostTab')) rememberHost(positions, tab, true)
}

type Departure = { box?: DOMRect; slot?: HandSlot; install?: InstallEvent }

function scoreAnchor(side: Side, uid: string) {
  const tab = '.hostTab[data-host="' + CSS.escape(uid) + '"]'
  for (const selector of ['dialog[open] [data-score-pile] ' + tab, '.scoreTray ' + tab, '.pilot.' + side + ' .track']) {
    const el = document.querySelector<HTMLElement>(selector)
    const box = el && visibleBox(el)
    if (box) return { el, box }
  }
}

// The score row or drawer can disappear at the very same commit as the
// card. Read just the departing tabs. An open fan's exact copy takes priority.
export function captureScoreHosts(before: View, view: View, side: Side) {
  const source = before.runSource?.uid
  if (source && before.runner.other.some(f => f.uid === source) &&
      view[side].scored.some(f => f.hosted?.some(child => child.uid === source))) {
    const box = visibleBox(document.querySelector('[data-run-source="' + CSS.escape(source) + '"] .relayArt'))
    if (box) captureFanSlot(view, source, box, true)
  }
  for (const root of before[side].scored) {
    if (!root.hosted?.length) continue
    const next = view[side].scored.find(f => f.uid === root.uid)
    if (next?.hosted === root.hosted) continue
    const kept = new Set(next && hostedRows(next).map(row => row.face.uid))
    const gone = hostedRows(root).filter(row => !kept.has(row.face.uid))
    if (!gone.length) continue
    const slot = scoreAnchor(side, root.uid)
    if (slot) for (const { face } of gone) captureFanSlot(view, face.uid, smallCard(slot.box), true)
  }
}

export function hostArrivals(moves: ReturnType<typeof hostChanges>, cardArt: Artwork, from: (uid: string) => Departure, view: View) {
  // One flight per tab. Keep the latest explicit arrival ahead of any
  // position-only changes and retain every copy in the log.
  const tabs: typeof moves = new Map()
  for (const move of moves.values()) {
    const prior = tabs.get(move.root.uid)
    const next = eventPosition(view, move.event), previous = eventPosition(view, prior?.event)
    if (!prior || (next && previous ? next >= previous : (move.at ?? 0) >= (prior.at ?? 0)))
      tabs.set(move.root.uid, move)
  }
  const stops: (() => void)[] = []
  for (const { root, face, parent, handUid } of tabs.values()) {
    const score = view.corp.scored.includes(root) ? 'corp' : view.runner.scored.includes(root) ? 'runner' : undefined
    const tab = score ? scoreAnchor(score, root.uid)?.el :
      document.querySelector<HTMLElement>('.arena .face[data-uid="' + CSS.escape(root.uid) + '"] ~ .hostTab')
    if (!tab) continue
    const source = from(handUid ?? face.uid)
    const side = hostedOwner(face, parent)
    const stop = prepareFlight(tab, () => dock(tab, face, side, cardArt, source), undefined, source.slot && holdHand([source.slot]))
    if (stop) stops.push(stop)
  }
  return stops
}

function dock(tab: HTMLElement, face: Face, side: Side, cardArt: Artwork, { box, slot, install }: Departure) {
  const tuck = tab.dataset.kind === 'tuck'
  const rig = tuck && tab.closest<HTMLElement>('.rig')
  const wrap = tab.parentElement!
  const end = settledBox(tab)
  // The first tuck nudges every card down. Aim at its resting position
  // even while the row is gliding or the player has just scrolled it.
  if (rig && wrap.offsetParent === rig) {
    const mat = rig.getBoundingClientRect()
    const center = settledCenter(rig, mat)
    end.x = center.x - mat.width / 2 + wrap.offsetLeft + tab.offsetLeft - rig.scrollLeft
    end.y = center.y - mat.height / 2 + wrap.offsetTop + tab.offsetTop - rig.scrollTop
    end.width = tab.offsetWidth
    end.height = tab.offsetHeight
  }
  const destination = () => previousFace(side, face, cardArt)
  if (!visibleBox(tab, end, true)) return exitHand(tab, end, side, destination, slot)
  const table = tab.closest('.table') ?? document.querySelector('.table')!
  const score = tab.matches('[data-kind=score], .track')
  const batch = cardFlight('installFlight hostFlight ' + side, { fill: 'backwards', easing: 'ease-out' })
  const { layer, moves, fx: animate } = batch
  const x = midX(end), y = midY(end)
  const width = tuck ? end.width : Math.min(106, end.width * 2.4)
  const height = width / .715
  const pose = (a: number, b: number, scale = 1, degrees = 0) =>
    `translate(${a}px, ${b}px) translate(-50%, -50%) rotate(${degrees}deg) scale(${scale})`
  const start = installStart(table, install, box, slot)
  const glow = (delay: number) => moves.push(boardFlash(tab, {
    style: 'ring', color: side === 'corp' ? 'var(--ember)' : 'var(--mint)', ms: 200, delay, peak: .26,
  }))
  if (tuck && !start) {
    // The new handle of a concealed card can't identify its source.
    // Raise only the artwork from behind the host. Keep the hit area still.
    const art = tab.querySelector('.hostArt:not(.hostRear)')!
    animate(tab, [{ opacity: 0 }, { opacity: 1 }], 115)
    animate(art, [{ transform: 'translateY(72%)' }, { transform: 'translateY(-2px)', offset: .78 },
      { transform: 'none' }], 230)
    glow(130)
    return trackFlight(moves, () => {}, [tab], { input: 'finish' })
  }
  const tile = installPrint(batch, destination, width, height, slot)
  const scale = slot ? slot.width / width : start?.width ? Math.min(2.2, start.width / width) : .45
  const takeoff = start ? { transform: pose(start.x, start.y, scale, slot?.angle ?? (start.fan ? 0 : 5)), opacity: 1 }
    : { transform: pose(x, y - 16, .8), opacity: 0 }
  if (score) {
    // A score bar has no lip or socket. Shrink the public face (or
    // anonymous sleeve) toward the tab or, on compact rails, the bar.
    const rise = y < innerHeight / 2 ? 54 : -54
    animate(tile, [takeoff,
      { transform: pose(Math.max(width / 2, Math.min(innerWidth - width / 2, x)), y + rise), opacity: 1, offset: .54 },
      { transform: pose(x, y, .32), opacity: 0 },
    ], 396)
    if (tab.matches('.hostTab')) animate(tab, [{ opacity: 0 }, { opacity: 1 }], 100, 300)
  } else if (tuck) {
    // Slide the bottom of the incoming card behind the lip of the host.
    // Clip the flying copy so it can cross the hand and rig scrollports.
    const host = tab.previousElementSibling!
    const sign = start && start.x < x ? -1 : 1
    animate(host, [{}, { translate: -5 * sign + 'px 6px', rotate: -3 * sign + 'deg', offset: .46 },
      { translate: '0 2px', rotate: sign + 'deg', offset: .81 }, {}], 402, 0, 'ease-in-out')
    animate(tile, [
      takeoff,
      { transform: pose(x + sign * width * .56, y, 1, 10 * sign), opacity: 1, offset: .4 },
      { transform: pose(x + 7 * sign, y - 3, 1.02, -3 * sign), opacity: 1, offset: .65 },
      { transform: pose(x, end.top + height / 2), opacity: 1 },
    ], 402, 0, 'cubic-bezier(.35,.08,.24,1)')
    animate(tile, [{ clipPath: 'inset(0 0 0% 0)' },
      { clipPath: 'inset(0 0 ' + 100 * (1 - end.height / height) + '% 0)' }], 262, 140, 'ease-in-out')
    animate(tab, [{ opacity: 0 }, { opacity: 1 }], 55, 347)
  } else {
    if (start) {
      const svg = document.createElementNS(svgNS, 'svg')
      layer.prepend(svg)
      trace(svg, moves, `M${start.x} ${start.y} Q${x - 28} ${(start.y + y) / 2} ${x} ${y}`, 22, 375)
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
  glow(tuck ? 350 : 387)
  if (start?.fan || score && tab.closest('dialog[open]')) appendFanFlight(layer)
  else appendEffect(table, layer)
  return trackFlight(moves, () => layer.remove(), [tab], { input: 'finish' })
}
