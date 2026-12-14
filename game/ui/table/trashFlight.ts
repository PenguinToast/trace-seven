import { msg, serverName } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { Artwork } from '../cards/artwork.ts'
import type { handPicks } from '../cards/pickMotion.ts'
import type { SabotageEvent, TrashEvent, View } from '../../types.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { part, sever, shred } from './trashCut.ts'
import { boardFlash, midX, previousFace } from './motionElements.ts'
import { afterBoardScroll, clearFlight } from './motionLifecycle.ts'
import { settledCenter } from './glide.ts'
import { discardName } from './presentation.ts'
import { departureBox, pileDestination } from './pileAnchor.ts'
import './trashFlight.css'

const stagger = 28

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

export function animateTrash(events: (TrashEvent | SabotageEvent)[], before: View, after: View, positions: Map<string, DOMRect>,
  cardArt: Artwork, payment?: ReturnType<typeof handPicks>) {
  const table = document.querySelector<HTMLElement>('.table')!
  return afterBoardScroll(table, () => {
    const mat = table.querySelector('.arena')!.getBoundingClientRect()
    const overlay = cardFlight('trashFlight')
    const { layer, moves, fx } = overlay
    const anchors = [table.querySelector('.arena')!]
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
      const lost = losses.hq + losses.rd
      const sites = lost ? sabotageSites(table, mat, pile) : undefined
      const end = sites?.end ?? pile
      if (end.el) anchors.push(end.el)
      let count = 0, arrival = 0
      if (sites) {
        layer.dataset.shred = ''
        for (const key of ['hq', 'rd'] as const) {
          const amount = losses[key]
          if (!amount) continue
          const source = sites[key]
          if (source.el) anchors.push(source.el)
          const arc = losses.hq && losses.rd ? (key === 'hq' ? -18 : 18) : 0
          arrival = shred(overlay, source, end, amount, sites.room, count++ * stagger, arc)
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
        // A grip payment can stop early. Only a recorded trash event
        // for the viewer's own copy can take a tile out of the chooser.
        const pick = side === before.side && e.zone === 'hand' && e.uid && e.id ? payment?.get(e.uid) : undefined
        if (shown.size >= 3 && !pick) continue
        const box = pick?.box ?? departureBox(table, before.side, e, positions, mat)
        if (!box) continue
        const slot = box.left + ',' + box.top
        if (shown.has(slot)) continue
        shown.add(slot)
        const prior = old.find(f => f.uid === e.uid)
        // A facedown replacement has no ID for the Runner. A paid trash
        // during access, by contrast, can reveal the face to both players.
        const face = e.id && prior?.id === e.id ? prior : { id: e.id, uid: e.uid ?? '' }
        arrival = Math.max(arrival, sever(overlay, box, end, pick?.tile ?? previousFace(side, face, cardArt), side, count * stagger, batch.length > 1))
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
      if (arrival) fx(part(layer, 'trashImpact', end.x, end.y), [
        { opacity: 0, scale: '.32' }, { opacity: .95, scale: '.49', offset: .18 }, { opacity: 0, scale: '1.28' },
      ], 233, arrival - 48)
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
    table.append(layer)
    return clearFlight(layer, moves, ...anchors)
  })
}
