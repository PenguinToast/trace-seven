import { duration } from '../animationSpeed.ts'
import type { Face } from '../../types.ts'
import { counterIcon, counterStamp } from '../cards/CardTokens.tsx'
import { showPurge } from './purgeMotion.ts'
import { rootRevealAt } from './rootPower.ts'
import type { BoardChange, CounterDelta } from './boardChanges.ts'
import type { MotionTarget } from './motionTargets.ts'
import { boardFlash, boardSource, midX, midY, svgNS, visibleBox, visibleFanCard } from './motionElements.ts'
import { beam } from './beam.ts'
import { afterBoardScroll, appendEffect, clearFlight, finishDeparture, groupFlights } from './motionLifecycle.ts'
import { pileAnchor } from './pileAnchor.ts'
import { trailDuration, transfer } from './effectTrail.ts'
import { gliding } from './glide.ts'
import './counterCircuit.css'

type Stamp = { amount: number; repeats: number; at: number; el: HTMLElement; rise: Animation }
type Circuit = { layer: HTMLElement; stamps: Map<string, Stamp>; glint?: Animation; trails?: ReturnType<typeof groupFlights> }
const rapidMs = 550
const rimMs = 315

function signed(amount: number, repeats: number) {
  const value = (amount > 0 ? '+' : '−') + Math.abs(amount)
  return repeats === 1 ? value : value + ' ×' + repeats
}

// Paint the outline once. A repeated payment or advance updates the
// same tally while this pulse and any incoming trails finish.
function edges(layer: HTMLElement, kind: string, delay = 0, stealthCredit?: true) {
  const pulseEdge = layer.querySelector(':scope > svg[data-stat="' + CSS.escape(kind) + '"]')
  if (pulseEdge) {
    pulseEdge.toggleAttribute('data-stealth', !!stealthCredit)
    return
  }
  const svg = document.createElementNS(svgNS, 'svg')
  svg.setAttribute('viewBox', '0 0 100 100')
  svg.setAttribute('preserveAspectRatio', 'none')
  svg.dataset.stat = kind
  if (stealthCredit) svg.dataset.stealth = 'true'
  const rim = document.createElementNS(svgNS, 'rect')
  rim.setAttribute('width', '100')
  rim.setAttribute('height', '100')
  rim.setAttribute('rx', layer.parentElement?.matches('[data-kind=socket]') ? '50' : '6')
  svg.append(rim)
  layer.prepend(svg)
  const pulse = svg.animate([
    { opacity: 0 }, { opacity: 1, offset: .09 },
    { opacity: 1, offset: .65 }, { opacity: 0 },
  ], { delay: duration(delay), duration: duration(rimMs), easing: 'ease-out' })
  pulse.id = 'boardMotion'
  pulse.onfinish = pulse.oncancel = () => svg.remove()
}

type Source = NonNullable<BoardChange['advanceFrom']>

function sourceBox(table: Element, source: Source, archives: Face[]) {
  if (source === 'pool') return visibleBox(table.querySelector('.pilot.corp .money'))
  const uid = CSS.escape(source.uid)
  const slot = visibleBox(boardSource(table, source.uid))
  if (slot) return slot
  const play = table.querySelector('.flash[data-play-uid="' + uid + '"]')
  if (play && Number(getComputedStyle(play).opacity) > .95) return visibleBox(play)
  // An operation can resolve before its target is chosen. Only start
  // at Archives if the viewer can identify that exact copy there.
  if (source.id && archives.some(f => f.uid === source.uid && f.id === source.id))
    return pileAnchor(table, 'corp', 'discard')?.box
}

function advanceTrail(circuit: Circuit, source: Source, archives: Face[]) {
  const trails = circuit.trails ??= groupFlights()
  trails.advance()
  const frame = requestAnimationFrame(() => {
    const { layer } = circuit
    const table = layer.closest('.table') ?? document.querySelector('.table')
    const card = layer.parentElement
    const to = visibleBox(card)
    if (!table || !to || !card || document.documentElement.classList.contains('still')) return
    if (card.closest('.hostFan[data-yield]')) return
    const origin = source === 'pool' ? undefined : visibleFanCard(source.uid)
    const from = origin?.getBoundingClientRect() ?? sourceBox(table, source, archives)
    if (!from) return edges(layer, 'advancement')

    // Join the nearest edge clear of the inspect button, lower on ice.
    const sx = midX(from), sy = midY(from)
    const right = sx > midX(to)
    const x = right ? to.right + 1 : to.left - 1
    const y = to.top + to.height * (card.closest('.icebank') ? .7 : .3)
    const elbow = x + Math.sign(sx - x) * Math.min(28, Math.abs(x - sx) / 3)
    const moves: Animation[] = []
    const route = beam('advanceTrail', moves, Math.abs(x - sx) > Math.abs(y - sy)
      ? [[sx, sy], [elbow, y], [x, y]] : [[sx, sy], [x, y]], 0, 207)
    const fan = (origin ?? card).closest('.hostFan')
    if (fan) fan.append(route)
    else appendEffect(table, route)
    trails.add(finishDeparture(route, moves))
    edges(layer, 'advancement', 136)
  })
  trails.add(() => cancelAnimationFrame(frame))
}

// The badge fits the exposed strip even on stacked copies. When the
// source has no badge (a breaker granting Charge), start on its face.
function counterPoint(card: Element, kind: string) {
  const badge = card.querySelector(':is(.token, .hostBadge)[data-stat="' + kind + '"]')
  for (const el of [badge, card]) {
    const box = visibleBox(el)
    if (!box) continue
    const x = midX(box), y = midY(box)
    if (card.contains(document.elementFromPoint(x, y))) return { x, y }
  }
}

function counterTrail(layer: HTMLElement, uid: string, { uid: source, kind }: NonNullable<BoardChange['counterFrom']>) {
  const table = document.querySelector('.table')!
  if (table.hasAttribute('data-seek')) return
  const card = layer.parentElement!
  const origin = visibleFanCard(source) ?? boardSource(table, source)
  // Multiple attachments share a closed tab. Only a single attachment
  // or an exposed fan card has its own unambiguous endpoint.
  if (!origin || origin === card || (origin.getAttribute('data-hosting') ?? source) !== source ||
      (card.getAttribute('data-hosting') ?? uid) !== uid) return
  return afterBoardScroll(layer, () => {
    if (document.querySelector('dialog[open]') || origin.closest('[data-yield]') || card.closest('[data-yield]')) return
    const from = counterPoint(origin, kind), to = counterPoint(card, kind)
    if (!from || !to) return
    const route = document.createElement('div')
    route.className = 'effectTrail counterTrail'
    route.setAttribute('aria-hidden', 'true')
    Object.assign(route.dataset, { stat: kind, from: source, to: uid })
    const packet = document.createElement('span')
    packet.append(counterIcon(kind))
    const fan = origin.closest('.hostFan') ?? card.closest('.hostFan')
    if (fan) fan.append(route)
    else appendEffect(table, route)
    const moves: Animation[] = []
    transfer(route, moves, from, to, 0, packet)
    return clearFlight(route, moves, origin, card)
  }, { cancelOnReframe: true, ready: () => !gliding(origin) && !gliding(card) })
}

function remove(el: Element) {
  for (const a of el.getAnimations({ subtree: true })) a.cancel()
  el.remove()
}

function retire({ layer, trails, glint }: Circuit) {
  trails?.()
  glint?.cancel()
  remove(layer)
}

// Only one value per kind. Three quick +1s read as +1 ×3, distinct
// from placing three at once. Never net an increase against a payment.
export class CounterMotion {
  private active = new Map<string, Circuit>()
  private stopPurge?: () => void
  private transfers = groupFlights()

  clear() {
    this.transfers()
    this.stopPurge?.()
    this.stopPurge = undefined
    for (const circuit of this.active.values()) retire(circuit)
    this.active.clear()
  }

  recentAdvance(uid?: string) {
    const stamp = uid && this.active.get(uid)?.stamps.get('advancement')
    if (stamp && stamp.amount > 0 && performance.now() - stamp.at < rapidMs)
      return signed(stamp.amount, stamp.repeats)
  }

  show(targets: MotionTarget[], archives: Face[]) {
    this.transfers()
    if (targets.length) {
      this.stopPurge?.()
      this.stopPurge = undefined
    }
    for (const [uid, circuit] of this.active) {
      if (!circuit.layer.isConnected) {
        retire(circuit)
        this.active.delete(uid)
      }
    }
    if (document.documentElement.classList.contains('still')) return
    if (targets.some(t => t.purge?.length)) this.stopPurge = showPurge(targets.flatMap(t => t.purge ?? []))
    // A turn can refill many banks at once. Read visibility across the
    // whole batch before mounting any stamps. Fan visibility is known.
    const hits = []
    for (const { counters, uid: surface, hosted, fan, advanceFrom, counterFrom, rootPower } of targets) {
      if (!surface || !counters?.length) continue
      const key = CSS.escape(surface)
      // Attachments share a tab, independent of the host's own counters.
      const uid = hosted ? 'tab:' + surface : surface
      // A resolving run event has a portrait on the ribbon instead
      // of a slot in the rig. Show its credit changes there.
      const card = hosted ? document.querySelector('.table .arena .face[data-uid="' + key + '"] ~ .hostTab')
        : fan ?? document.querySelector('.table :is(.arena, .pilot) [data-uid="' + key + '"]') ??
          document.querySelector('.table [data-run-source="' + key + '"] .relayArt')
      // The last click can pan a short mat. A live tally follows its
      // card through the pan, even if its center briefly leaves view.
      if (card && (fan || this.active.get(uid)?.layer.parentElement === card || visibleBox(card)))
        hits.push({ card, uid, copy: hosted ?? surface, counters, advanceFrom, counterFrom, rootPower })
    }
    for (const { card, uid, copy, counters, advanceFrom, counterFrom, rootPower } of hits) {
      let circuit = this.active.get(uid)
      if (circuit && circuit.layer.parentElement !== card) {
        retire(circuit)
        this.active.delete(uid)
        circuit = undefined
      }
      if (!circuit) {
        const layer = document.createElement('span')
        layer.className = 'counterCircuit'
        layer.setAttribute('aria-hidden', 'true')
        card.append(layer)
        circuit = { layer, stamps: new Map() }
        this.active.set(uid, circuit)
      }
      const route = counterFrom && counterTrail(circuit.layer, copy, counterFrom)
      this.transfers.add(route)
      const delay = route ? trailDuration - 60 : rootPower && !rootPower.from.rezzed ? rootRevealAt : 0
      // Sample a continuing rise before adding the light that surrounds it.
      for (const delta of counters) this.stamp(uid, circuit, delta, advanceFrom ? 175 : delay + 94)
      const recurring = counters.find(c => c.kind === 'recurringCredit')
      if (recurring) {
        circuit.glint?.cancel()
        const badge = recurring.amount > 0 && card.querySelector(':is(.token, .hostBadge)[data-stat=recurringCredit]')
        if (badge) {
          // Finish with the rim so both layers retire in the same frame.
          const lag = 64
          circuit.glint = boardFlash(badge, { color: '#fff0b2', style: 'ring', ms: rimMs - lag, delay: delay + lag, peak: .24 })
          circuit.glint.id = 'boardMotion'
        }
      }
      if (advanceFrom) advanceTrail(circuit, advanceFrom, archives)
      else edges(circuit.layer, counters[0].kind, delay, counters[0].stealthCredit)
    }
  }

  private stamp(uid: string, { layer, stamps }: Circuit, { kind, amount, stealthCredit }: CounterDelta, delay: number) {
    const at = performance.now()
    const last = stamps.get(kind)
    const repeats = last && last.amount === amount && at - last.at < rapidMs &&
      last.el.hasAttribute('data-stealth') === !!stealthCredit ? last.repeats + 1 : 1
    const value = signed(amount, repeats)
    const el = last?.el ?? counterStamp(kind, value)
    el.toggleAttribute('data-stealth', !!stealthCredit)
    // Keep this kind in the same row and resume its rise, even when
    // the previous value was still waiting on the incoming light.
    let start: Keyframe = { opacity: 0, translate: '0 5px', scale: 1 }
    if (last) {
      const { opacity, translate, scale } = getComputedStyle(last.el)
      start = { opacity, translate, scale }
      last.rise.cancel()
      el.lastChild!.nodeValue = value
    } else layer.append(el)
    const rise = el.animate([
      start,
      { opacity: 1, translate: '0 0', scale: 1.08, offset: .13 },
      { scale: 1, offset: .26 },
      { opacity: 1, translate: '0 0', offset: .78 },
      { opacity: 0, translate: '0 -6px' },
    ], { duration: duration(505) + 155, delay: last ? 0 : duration(delay), fill: 'both' })
    stamps.set(kind, { amount, el, repeats, at, rise })
    rise.id = 'boardMotion'
    rise.onfinish = rise.oncancel = () => {
      if (stamps.get(kind)?.rise !== rise) return
      stamps.delete(kind)
      if (!stamps.size && this.active.get(uid)?.layer === layer) {
        // Retire the last stamp with its outline. Mutating the children
        // before getAnimations() would force an extra board style pass.
        this.active.delete(uid)
        remove(layer)
      } else el.remove()
    }
  }
}

// When a fast score removes the root, carry the last pulse and total
// into the flip. This layer only uses the public advancement count.
export function arcTally(change: string, total: number) {
  const el = document.createElement('span')
  el.className = 'arcTally'
  el.append(counterStamp('advancement', change), counterStamp('advancement', String(total)))
  return el
}
