import type { AccessDeparture } from './accessPull.ts'
import type { CardLoss } from './cardLoss.ts'
import { readLosses, recapLosses, revealLoss } from './lossMotion.ts'
import { msg, serverName } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { Artwork } from '../cards/artwork.ts'
import type { handPicks } from '../cards/pickMotion.ts'
import type { SabotageEvent, TrashEvent, View } from '../../types.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { departingArt, launchHandFlight, part } from './handPickup.ts'
import { departingHQ } from './agendaFeedback.ts'
import { sever, shred, trashImpact, trashStagger as stagger } from './trashCut.ts'
import { boardFlash, midX, midY, previousFace } from './motionElements.ts'
import { finishDeparture, measureFlightMat } from './motionLifecycle.ts'
import { settledCenter } from './glide.ts'
import { discardName } from './presentation.ts'
import { departingSleeves, previousHandSlot, takeHandSlot, type HandSlot } from './handOrigins.ts'
import { departureBox, pileDestination } from './pileAnchor.ts'
import { appendFanFlight, inHostFan } from './fanOrigins.ts'
import { sabotagedHQ } from './zoneMoves.ts'
import './trashFlight.css'

type Pile = ReturnType<typeof pileDestination>

// When the centrals are scrolled away, the folded pile controls can share
// one point. Stage the three labeled piles in the same order as the board.
function sabotageSites(table: Element, mat: DOMRect, end: Pile) {
  const hq = pileDestination(table, 'corp', mat, 'hand')
  const rd = pileDestination(table, 'corp', mat, 'deck')
  // The top hand often sits directly above R&D. Separation on either
  // axis leaves room for its own cut without moving the other two piles.
  const fan = hq.el?.closest('.opponentHand')
  const space = (a: Pile, b: Pile) => Math.min(
    Math.abs(a.x - b.x),
    ...[hq, a, b].map(p => 2 * Math.min(p.x, innerWidth - p.x)),
    ...[a, b].map(p => Math.max(Math.abs(hq.x - p.x), fan ? Math.abs(hq.y - p.y) : 0)),
  )
  const room = space(rd, end)
  if (room >= 74 && (fan || hq.el?.closest('.site')) && rd.el?.closest('.site') && end.el?.closest('.site')) {
    // A server icon can be visible while part of the fan is clipped.
    const pad = Math.min(56, room * .42, mat.height / 3)
    const fit = (p: Pile) => ({ ...p, y: Math.max(mat.top + pad, Math.min(mat.bottom - pad, p.y)) })
    return { hq: fan ? hq : fit(hq), rd: fit(rd), end: fit(end), room }
  }
  const pitch = Math.min(138, (mat.width - 10) / 3)
  const slot = (i: number) => {
    const x = mat.left + mat.width / 2 + (table.classList.contains('corp') ? -i : i) * pitch
    const y = mat.top + mat.height / 2 - 18
    return { x, y, top: y, el: undefined }
  }
  const deck = slot(0), archives = slot(1)
  const available = fan ? space(deck, archives) : 0
  if (available >= 74) return { hq, rd: deck, end: archives, room: available }
  return { hq: slot(-1), rd: deck, end: archives, room: pitch }
}

// Put the loss in the open space facing the Runner, away from the server
// title. Temporarily replace "No ice" where it's close to the root.
function labelY(pile: Pile, room: number, mat: DOMRect, { fx }: CardFlight) {
  if (pile.el?.closest('.opponentHand')) {
    // Keep the label on the lower edge of the fan, clear of R&D below.
    const bottom = pile.y + (pile.y - pile.top)
    return Math.max(mat.top + 16, bottom - 10)
  }
  const site = pile.el?.closest('.site')
  const gap = Math.min(66, room * .57)
  const toward = site?.closest('.table.corp') ? -1 : 1
  const empty = site?.querySelector('.icebank > small')
  const center = empty && settledCenter(empty, empty.getBoundingClientRect()).y
  const near = center != null && Math.abs(center - pile.y) < gap + 42
  const y = pile.y + toward * (near ? Math.max(gap, toward * (center - pile.y)) : gap)
  if (empty && near) fx(empty, [{ opacity: 0 }, { opacity: 0, offset: .91 }, { opacity: 1 }], 935)
  const legend = site?.querySelector('.node small')
  if (legend) fx(legend, [{ opacity: 0 }, { opacity: 0, offset: .72 }, { opacity: 1 }], 495)
  return Math.max(mat.top + 16, Math.min(mat.bottom - 16, y))
}

// Level each chosen face just clear of its original slot before the cut.
// getBoundingClientRect includes the tilt of the old fan.
function hqCuts(slots: HandSlot[], before: View, mat: DOMRect,
  sites: ReturnType<typeof sabotageSites>) {
  const far = before.side === 'runner'
  // Closing the chooser can pan R&D and Archives under the old hand.
  // Keep the cuts separate, even when the fan was scrolled into the middle.
  const above = Math.min(sites.rd.y, sites.end.y) - 40
  const below = Math.max(sites.rd.y, sites.end.y) + 40
  return slots.map(slot => {
    const { box: from, angle } = slot
    const tilt = Math.abs(angle) * Math.PI / 180
    const size = from.height / (Math.cos(tilt) + .715 * Math.sin(tilt))
    const edge = far ? Math.max(0, Math.min(mat.top, from.top)) : mat.top
    const upper = far ? above - edge >= size * .7 : mat.bottom - below < size * .7
    const low = upper ? edge : below, high = upper ? above : mat.bottom
    const height = Math.min(size, Math.max(40, high - low))
    const width = .715 * height
    const y = midY(from) + (far ? 1 : -1) * height * .18
    const top = Math.max(low, Math.min(high - height, y - height / 2))
    const box = new DOMRect(midX(from) - width / 2, top, width, height)
    const ms = Math.min(180, Math.max(90, 60 + Math.abs(midY(box) - midY(from)) * .8))
    return { box, lift: { slot, ms } }
  })
}

// A grip payment can stop early. Only confirmed losses can lift a
// choice. The Runner can also see the focused HQ face under a temporary
// handle which will be reassigned as soon as the next access starts.
function handLoss(e: TrashEvent, before: View, positions: Map<string, DOMRect>, payment?: ReturnType<typeof handPicks>) {
  const pick = e.side === before.side && e.uid && e.id ? payment?.get(e.uid) : undefined
  if (pick) {
    const { box, tile } = pick
    return { box, surface: tile, width: box.width, strip: box.height, clip: 'inset(0px)', angle: 0, back: false }
  }
  const accessed = departingHQ(e, before.corp.hand, before.accessing?.from === 'hq' ? before.focus : undefined)
  return takeHandSlot(positions, e.side, accessed?.uid ?? e.uid)
}

function raisedCard(slot: HandSlot, mat: DOMRect, far: boolean) {
  const height = Math.min(slot.width / .715, mat.height)
  const width = .715 * height
  const x = Math.max(mat.left, Math.min(mat.right - width, midX(slot.box) - width / 2))
  const y = midY(slot.box) + (far ? .2 : -.2) * height
  const top = Math.max(mat.top, Math.min(mat.bottom - height, y - height / 2))
  return new DOMRect(x, top, width, height)
}

export function animateTrash(events: (TrashEvent | SabotageEvent)[], named: CardLoss[], before: View, after: View, positions: Map<string, DOMRect>,
  cardArt: Artwork, payment?: ReturnType<typeof handPicks>, departure?: AccessDeparture) {
  const table = document.querySelector<HTMLElement>('.table')!
  const arena = table.querySelector<HTMLElement>('.arena')!
  if (document.documentElement.classList.contains('still')) {
    if (!named.length) return
    const stage = measureFlightMat(arena), mat = stage.box
    const overlay = cardFlight('trashFlight', { fill: 'none' })
    overlay.layer.dataset.stationary = ''
    overlay.layer.dataset.motionLayer = ''
    const end = pileDestination(table, 'corp', mat, 'discard')
    const recap = recapLosses(overlay, { side: 'corp', mat, end, art: cardArt }, table, named, 0, true)
    table.append(overlay.layer)
    return readLosses(overlay, stage, [], { recap, still: true })
  }
  const chosen = sabotagedHQ(events, before.corp.hand, after.corp.hand)
    .flatMap(face => previousHandSlot(positions, face.uid) ?? []).slice(0, 5)
  const lostHQ = events.reduce((n, e) => n + (e.kind === 'sabotage' ? e.hq : 0), 0)
  const sleeves = departingSleeves(positions, 'corp', lostHQ - chosen.length)
  const departing = new Map<TrashEvent, HandSlot>()
  for (const e of events) if (e.kind === 'trash' && e.zone === 'hand') {
    const slot = handLoss(e, before, positions, payment)
    if (slot) departing.set(e, slot)
  }
  if (departure?.event.kind === 'trash' && events.includes(departure.event))
    departing.set(departure.event, departure.slot)
  const start = () => {
    const stage = measureFlightMat(arena), mat = stage.box
    const overlay = cardFlight('trashFlight')
    const { layer, moves, fx } = overlay
    layer.dataset.motionLayer = ''
    const anchors: Element[] = []
    let recap: ReturnType<typeof recapLosses> | undefined
    let fromFan = false
    const shown = new Set<string>()
    const old = [...before.rig, ...before.servers.flatMap(s => [...s.root, ...s.ice])]
    for (const side of new Set(events.map(e => e.side))) {
      const pile = pileDestination(table, side, mat, 'discard')
      const batch = events.filter(e => e.kind === 'trash').filter(e => e.side === side)
      const losses = { hq: 0, rd: 0 }
      for (const e of events) if (e.kind === 'sabotage' && side === e.side) {
        losses.hq += e.hq
        losses.rd += e.rd
      }
      const archives = side === 'corp' ? named : []
      const single = !batch.some(e => e.zone === 'deck' && departing.has(e)) && archives.length === 1 && losses.rd + batch.filter(e => e.zone === 'deck').length === 1
      const lost = losses.hq + losses.rd
      const sites = lost ? sabotageSites(table, mat, pile) : undefined
      const end = sites?.end ?? pile
      if (end.el) anchors.push(end.el)
      let count = 0, arrival = 0
      if (sites) {
        layer.dataset.shred = ''
        const cuts = hqCuts(chosen, before, mat, sites)
        for (const key of ['hq', 'rd'] as const) {
          const amount = losses[key]
          if (!amount || (single && key === 'rd')) continue
          const source = sites[key]
          if (source.el) anchors.push(source.el)
          const arc = losses.hq && losses.rd ? (key === 'hq' ? -18 : 18) : 0
          const cards = key === 'hq' ? cuts : []
          for (const { box, lift } of cards) {
            arrival = Math.max(arrival, sever(overlay, box, end, departingArt(lift.slot), 'corp',
              count++ * stagger, lost > 1, lift, 'sabotage'))
          }
          const backs = Math.min(amount, 5) - cards.length
          if (backs) {
            const fromHand = key === 'hq' && sleeves.length > 0
            // Pull the sleeves out from under the edge before cutting.
            const raised = fromHand && source.el?.closest('.opponentHand')
              ? { x: source.x, y: Math.max(source.y, Math.min(source.y + 46, sites.rd.y - 78)) } : undefined
            arrival = Math.max(arrival, shred(overlay, source, end, backs, sites.room, count++ * stagger,
              arc, 'corp', raised, fromHand ? sleeves : [], 'sabotage'))
          }
          // Keep each total on its pile. The cards can come from opposite
          // ends of a hand, and a compact board can pan as the choice closes.
          const label = part(layer, 'trashLoss', source.x, labelY(source, sites.room, mat, overlay))
          label.dataset.from = key
          label.textContent = motionText(msg(key === 'hq' ? 'HQ' : 'R&D')) + ' −' + amount
          fx(label, [
            { opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none', offset: .11 },
            { opacity: 1, offset: .82 }, { opacity: 0 },
          ], 825)
        }
      }
      for (const e of batch) {
        if (single && e.zone === 'deck') continue
        const slot = departing.get(e)
        const lift = slot && !slot.surface.matches('.choiceTile')
        const box = lift ? raisedCard(slot, mat, side !== before.side) :
          slot?.box ?? departureBox(table, before.side, e, positions, mat)
        if (!box) continue
        if (inHostFan(box)) fromFan = true
        if (e.zone !== 'hand') {
          const key = box.left + ',' + box.top
          if (shown.size >= 3 || shown.has(key)) continue
          shown.add(key)
        }
        const prior = old.find(f => f.uid === e.uid)
        // A facedown replacement has no ID for the Runner. A paid trash
        // during access, by contrast, can reveal the face to both players.
        const face = e.id && prior?.id === e.id ? prior : { id: e.id, uid: e.uid ?? '' }
        const image = slot ? departingArt(slot) : previousFace(side, e.facedown ? undefined : face, cardArt)
        const reveal = slot?.back && e.id ? previousFace(side, face, cardArt) : undefined
        arrival = Math.max(arrival, sever(overlay, box, end, image, side, count * stagger, batch.length > 1,
          lift ? { slot, ms: reveal ? 175 : 140, reveal } : undefined))
        count++
        // The centrals may fill the vacated slot when a remote vanishes.
        const gone = e.from && !after.servers.some(s => s.id === e.from)
        const name = gone && before.servers.find(s => s.id === e.from)?.label
        if (name) {
          const label = document.createElement('span')
          label.className = 'trashOrigin'
          label.textContent = motionText(serverName(name))
          label.style.left = midX(box) + 'px'
          label.style.top = Math.max(mat.top + 12, box.top - 14) + 'px'
          layer.append(label)
          fx(label, [{ opacity: 1 }, { opacity: 1, offset: .72 }, { opacity: 0 }], 410)
        }
      }
      if (single) {
        const source = sites?.rd ?? pileDestination(table, 'corp', mat, 'deck')
        if (source.el) anchors.push(source.el)
        // Let any chosen HQ cards complete their own cuts first.
        arrival = revealLoss(overlay, { side, mat, end, art: cardArt }, source, archives[0],
          arrival, losses.rd ? 'sabotage' : undefined)
      } else if (archives.length) {
        recap = recapLosses(overlay, { side, mat, end, art: cardArt }, table, archives, arrival + 85)
      }
      if (arrival) trashImpact(overlay, end, arrival)
      if (end.el) moves.push(boardFlash(end.el, { color: '#c6adff', style: 'halo', ms: 315, delay: arrival, peak: .26 }))
      const badge = document.createElement('span')
      badge.className = 'trashArrival'
      if (!end.el && side === 'runner') badge.dataset.seat = ''
      const delta = after[side].discard.length - before[side].discard.length
      badge.textContent = motionText(msg(discardName(side))) + (delta === batch.length + lost ? ' +' + delta : '')
      badge.style.left = Math.max(55, Math.min(innerWidth - 55, end.x)) + 'px'
      const belowIcon = end.el?.matches('.node span')
      const y = sites ? labelY(end, sites.room, mat, overlay) :
        belowIcon ? end.y + 24 : end.el ? Math.max(20, end.top - 14) : end.y
      badge.style.top = y + 'px'
      layer.append(badge)
      fx(badge, [
        { opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none', offset: .17 },
        { opacity: 1, transform: 'none', offset: .78 }, { opacity: 0, transform: 'translateY(-2px)' },
      ], 365, arrival)
    }
    if (!moves.length) return
    if (fromFan) appendFanFlight(layer)
    else table.append(layer)
    // Both the floating origin and the Heap stay put when a short
    // board auto-pans. Only a scroll affecting those anchors matters.
    const origin = fromFan && events.length === 1 && events[0].side === 'runner' ? layer : stage
    return named.length ? readLosses(overlay, stage, anchors, { recap }) : finishDeparture(layer, moves, origin, ...anchors)
  }
  // The floating fan is independent of the mat. Cut a confirmed
  // self-trash in the same paint that closes the gap between copies.
  if (events.length === 1 && events[0].kind === 'trash' && events[0].uid && inHostFan(positions.get(events[0].uid)))
    return start()
  const slots = [...chosen, ...sleeves, ...departing.values()]
  return launchHandFlight(arena, slots, start, { receipt: !!named.length })
}
