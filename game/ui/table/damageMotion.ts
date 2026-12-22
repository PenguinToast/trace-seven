import { msg } from '../../engine/messages.ts'
import { motionCard, motionText } from './motionText.ts'
import { cards } from '../../catalog.ts'
import type { BoardEvent, DamageHit, Face, View } from '../../types.ts'
import { guardLead } from './preventionMotion.ts'
import type { Artwork } from '../cards/artwork.ts'
import { damageCut, sharedDamageCut, type CardLoss } from './cardLoss.ts'
import { duration } from '../animationSpeed.ts'
import { kineticTiming, orbitalHit } from './kineticStrike.ts'
import { receiptPrint, spotlight } from './receiptAccent.ts'
import { cardFlight } from './cardFlight.ts'
import { readLosses, recapLosses, revealLoss } from './lossMotion.ts'
import { installedSelector, midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll, appendEffect, finishDeparture, measureFlightMat } from './motionLifecycle.ts'
import { departingSleeves, handOrigin, previousHandSlot, type HandSlot } from './handOrigins.ts'
import { pileDestination } from './pileAnchor.ts'
import { runnerBox } from './runLight.ts'
import { departingArt, holdHand } from './handPickup.ts'
import { sever, shred } from './trashCut.ts'

type Point = { x: number; y: number }
type Loss = { face: Face; slot: HandSlot; hit: DamageHit; index: number }
const center = (box: DOMRect): Point => ({ x: midX(box), y: midY(box) })

// A reaction can take a card back out of the Heap during the same step.
// Count each new arrival once. Only the Runner gets a cut at a specific
// Grip slot. The Corp's artwork comes from the public damage receipts.
function heapLosses(hits: DamageHit[], previous: View, view: View, positions: Map<string, DOMRect>) {
  const old = new Set(previous.runner.discard.map(f => f.uid))
  const added = view.runner.discard.filter(f => !old.has(f.uid))
  const losses: Loss[] = []
  let count = 0
  for (const hit of hits) for (const { uid, id } of hit.lost) {
    const arrival = added.findIndex(f => f.id === id && (!uid || f.uid === uid))
    if (arrival < 0) continue
    added.splice(arrival, 1)
    count++
    const slot = view.side === 'runner' && uid && previousHandSlot(positions, uid)
    if (losses.length >= 5 || !slot) continue
    const face = previous.runner.hand.find(f => f.uid === uid && f.id === id)
    if (face) losses.push({ face, slot, hit, index: losses.length })
  }
  return { losses, count }
}

// Give adjacent losses enough room for separate labels. Keep isolated
// cards over their own slots and leave the rest of the grip undisturbed.
function lift(losses: Loss[], mat: DOMRect, header: number) {
  const sorted = [...losses].sort((a, b) => midX(a.slot.box) - midX(b.slot.box))
  const cell = Math.min(160, (mat.width - 12) / sorted.length)
  // Keep the cut below the damage breakdown. On short mats the receipt
  // already lists the trashed cards, so skip the duplicate labels.
  const labels = mat.height >= header + 128
  const inset = Math.min(mat.height - 66, header + (labels ? 48 : 0))
  let left = mat.left + 6
  // Lay out from left to right, then animate in the order of the hits.
  return sorted.map((loss, i) => {
    const { box } = loss.slot
    const right = mat.right - 6 - cell * (sorted.length - i - .5)
    const x = Math.min(right, Math.max(left + cell / 2, midX(box)))
    left = x + cell / 2
    const width = Math.min(box.width * 1.04, cell - 6, (mat.height - inset - 6) / 1.4)
    const y = Math.max(mat.top + inset + width * .7, Math.min(mat.bottom - 6 - width * .7, midY(box) - 39))
    return { ...loss, x, y, width, cell, labels }
  }).sort((a, b) => a.index - b.index)
}

function source(table: Element, hit: DamageHit, last: DamageHit) {
  if (!hit.source) return
  if (hit.sourceUid) {
    const el = table.querySelector('.arena ' + installedSelector(hit.sourceUid))
    const box = visibleBox(el)
    if (box) return center(box)
  }
  // An operation or an older recording may only give us a name. Start
  // at the matching receipt instead of guessing which copy did damage.
  const label = hit.source === last.source && visibleBox(table.querySelector('.hitRegion .hitLabel'))
  if (label) return { x: midX(label), y: label.bottom }
}

export function animateDamage(hits: DamageHit[], previous: View, view: View, positions: Map<string, DOMRect>,
  art: Artwork, named?: CardLoss[], kinetic = false, events: BoardEvent[] = []) {
  const table = document.querySelector<HTMLElement>('.table')!
  const still = document.documentElement.classList.contains('still')
  const { losses, count } = still ? { losses: [], count: 0 } : heapLosses(hits, previous, view, positions)
  const hidden = Math.min(5, count) - losses.length
  const sleeves = departingSleeves(positions, 'runner', hidden)
  return afterBoardScroll(table, () => {
    if (table.matches('[data-seek]')) return
    const strikeMs = !still && kinetic && hits.some(h => h.source === 'orbital_superiority' && !h.lethal && h.amount > 0)
      ? kineticTiming.hit : 0
    if (document.querySelector('dialog[open], .pickImpact')) {
      if (strikeMs) return spotlight(table, art, 'orbital_superiority', orbitalHit(), strikeMs, 'orbitalHit')
      return
    }
    const arena = table.querySelector('.arena')!
    const stage = named && measureFlightMat(arena)
    const mat = stage ? stage.box : arena.getBoundingClientRect()
    const heap = pileDestination(table, 'runner', mat, 'discard')
    const last = hits.at(-1)!
    const origins = new Map(still ? [] : hits.map(hit => [hit, source(table, hit, last)]))
    const flight = cardFlight('shockline', { fill: still ? 'none' : 'both', wait: still ? 0 : guardLead(events) })
    const { layer, moves, fx } = flight
    layer.dataset.damage = last.type
    if (still) layer.dataset.stationary = ''
    function part(name: string, at: Point, hit: DamageHit) {
      const el = document.createElement('div')
      el.className = name
      el.dataset.damage = hit.type
      el.style.left = at.x + 'px'
      el.style.top = at.y + 'px'
      layer.append(el)
      return el
    }
    const lit = new Set<string>()
    function strike(hit: DamageHit, target: Point, delay: number) {
      const from = origins.get(hit)
      if (from) {
        const key = from.x + ',' + from.y
        if (!lit.has(key)) {
          lit.add(key)
          fx(part('shockFlare', from, hit), [
            { opacity: 0, scale: .3 }, { opacity: 1, scale: 1, offset: .36 }, { opacity: 0, scale: 1.34 },
          ], 245, delay)
        }
        const wire = part('shockWire', from, hit)
        const dx = target.x - from.x, dy = target.y - from.y
        wire.style.width = Math.hypot(dx, dy) + 'px'
        wire.style.rotate = Math.atan2(dy, dx) + 'rad'
        fx(wire, [
          { opacity: 0, transform: 'scaleX(0)' }, { opacity: 1, offset: .2 },
          { transform: 'scaleX(1)', offset: .44 }, { opacity: .9, offset: .74 }, { opacity: 0, transform: 'scaleX(1)' },
        ], 340, delay + 20)
      }
      fx(part('shockRing', target, hit), [
        { opacity: 0, scale: .12 }, { opacity: 1, scale: .35, offset: .19 }, { opacity: 0, scale: 1.43 },
      ], 281, delay + 138)
    }

    const receipt = table.querySelector<HTMLElement>('.hitRegion .hitCard')
    const titles = receipt?.querySelector<HTMLElement>('.hitLosses') ?? undefined
    const header = receipt ? receipt.offsetTop + receipt.offsetHeight - (titles?.offsetHeight ?? 0) + 6 : 0
    const area = new DOMRect(mat.x, mat.y + header, mat.width, mat.height - header)
    const scene = { side: 'runner', mat: area, end: heap, art } as const
    // If a tall breakdown fills the mat, leave the original text visible.
    const faces = titles ? named : undefined
    let revealed = false
    let arrival = 0
    if (!still && (!losses.length || hidden)) {
      const fan = handOrigin(positions, 'runner')
      const grip = fan ?? visibleBox(table.querySelector('.pilot.runner .seatHand')) ??
        visibleBox(table.querySelector('.pilot.runner [data-pile=hand]')) ?? runnerBox(table)
      if (grip) {
        const origin = center(grip)
        // A Grip counter can sit against the screen edge, outside the
        // mat. Bring the shared cut inside and clear of the damage label.
        const room = Math.min(160, mat.width * .55)
        const margin = room * .8
        const x = Math.max(mat.left + margin, Math.min(mat.right - margin, origin.x))
        const y = Math.min(mat.bottom - 45, Math.max(mat.top + header + 45, origin.y))
        const raised = hidden && (x !== origin.x || y !== origin.y) ? { x, y } : undefined
        if (faces?.length === 1 && count === 1 && area.height >= 92) {
          strike(last, origin, 0)
          arrival = revealLoss(flight, scene, origin, faces[0], 150, sharedDamageCut(hits))
          revealed = true
        } else {
          strike(last, raised ?? origin, 0)
          if (hidden) arrival = shred(flight, origin, heap, hidden, room,
            raised ? 52 : 128, 0, 'runner', raised, sleeves, sharedDamageCut(hits))
        }
      }
    }
    for (const { face, slot, hit, index, x, y, width, cell, labels } of lift(losses, mat, header)) {
      const delay = index * 55
      const top = y - width * .7
      strike(hit, { x, y: top + width * .3 }, delay)
      const raised = new DOMRect(x - width / 2, top, width, width * 1.4)
      const landing = sever(flight, raised, heap, departingArt(slot), 'runner',
        delay + 118, count > 1, { slot, ms: 145 }, damageCut(hit))
      arrival = Math.max(arrival, landing)
      const glow = part('damageLoss', { x, y }, hit)
      glow.style.width = width + 'px'
      fx(glow, [{ opacity: 0 }, { opacity: 1, offset: .3 }, { opacity: 0 }], 121, delay + 222)
      if (!labels) continue
      const label = part('shockTitle', { x, y: top - 6 }, hit)
      label.style.maxWidth = cell - 4 + 'px'
      label.textContent = motionCard(cards[face.id!])
      fx(label, [{ opacity: 0 }, { opacity: 1, offset: .22 }, { opacity: 1, offset: .8 }, { opacity: 0 }], 376, delay + 171)
    }
    if (arrival && view.runner.discard.length - previous.runner.discard.length === count) {
      const badge = part('shockHeap', {
        x: Math.max(45, Math.min(innerWidth - 45, heap.x)), y: heap.el ? Math.max(18, heap.top - 16) : heap.y,
      }, last)
      badge.textContent = motionText(msg('Heap')) + ' +' + count
      fx(badge, [
        { opacity: 0, transform: 'translateY(5px)' }, { opacity: 1, transform: 'translateY(-3px)', offset: .23 },
        { opacity: 1, offset: .73 }, { opacity: 0, transform: 'translateY(-10px)' },
      ], 335, arrival - 76)
    }
    // Multi-hit recaps include recent losses, but only new arrivals
    // take a trip to the pile or contribute to its balance badge.
    const recap = faces && !revealed
      ? recapLosses(flight, scene, table, faces, arrival, still) : undefined
    // Let the rods land before lifting the lost cards. Both parts share
    // the existing interruptible receipt and its replay speed.
    if (strikeMs) {
      for (const move of moves) {
        const effect = move.effect!
        effect.updateTiming({ delay: (effect.getTiming().delay ?? 0) + duration(strikeMs * .78) })
      }
      const box = receiptPrint(flight, 'orbital_superiority', art, orbitalHit(), strikeMs, 'orbitalHit')
      const bounds = area.height < 92 ? mat : area
      Object.assign(box.style, { left: bounds.x + 'px', top: bounds.y + 'px', width: bounds.width + 'px', height: bounds.height + 'px' })
    }
    if (!moves.length) return
    appendEffect(table, layer)
    if (stage && (revealed || recap)) return readLosses(flight, stage, heap.el ? [heap.el] : [], { recap, still, titles })
    return finishDeparture(layer, moves)
  }, { receipt: !!named, hold: holdHand([...losses.map(loss => loss.slot), ...sleeves]) })
}
