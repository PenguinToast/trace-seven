import { duration } from '../animationSpeed.ts'
import type { Face } from '../../types.ts'
import { counterStamp } from '../cards/CardTokens.tsx'
import { showPurge } from './purgeMotion.ts'
import { rootRevealAt } from './rootPower.ts'
import type { BoardChange, CounterDelta } from './boardChanges.ts'
import { boardSource, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { finishDeparture, groupFlights } from './motionLifecycle.ts'
import { pileAnchor } from './pileAnchor.ts'
import './counterCircuit.css'

type Stamp = { amount: number; repeats: number; at: number; el: HTMLElement; rise: Animation }
type Circuit = { layer: HTMLElement; stamps: Map<string, Stamp>; trails?: ReturnType<typeof groupFlights> }
const rapidMs = 550

function signed(amount: number, repeats: number) {
  const value = (amount > 0 ? '+' : '−') + Math.abs(amount)
  return repeats === 1 ? value : value + ' ×' + repeats
}

// Both halves light up toward the counter corner. Normalized coordinates
// keep the paths on the card during hover, scroll and ice rotation.
function edges(layer: HTMLElement, kind: string, delay = 0, incoming?: 'left' | 'right') {
  // Repeated payments update one tally while its outline is still
  // lighting up. Avoid painting several identical dashed paths at once.
  if (!incoming && layer.querySelector(':scope > svg[data-stat="' + CSS.escape(kind) + '"]')) return
  const svg = document.createElementNS(svgNS, 'svg')
  svg.setAttribute('viewBox', '0 0 100 100')
  svg.setAttribute('preserveAspectRatio', 'none')
  svg.dataset.stat = kind
  const left = incoming ? 'M0 30 ' : 'M0 6 '
  const start = incoming === 'right' ? 'M100 30 V6 Q100 0 94 0 H6 Q0 0 0 6 ' : left
  const upper = incoming === 'right' ? 'M100 30 V94' : left + 'V6 Q0 0 6 0 H94 Q100 0 100 6 V94'
  const paths = layer.parentElement?.matches('[data-kind=socket]')
    ? ['M50 0 A50 50 0 0 0 50 100', 'M50 0 A50 50 0 0 1 50 100']
    : [upper, start + 'V94 Q0 100 6 100 H94 Q100 100 100 94']
  for (const d of paths) {
    const path = document.createElementNS(svgNS, 'path')
    path.setAttribute('pathLength', '100')
    path.setAttribute('d', d)
    svg.append(path)
  }
  layer.prepend(svg)
  const draw = svg.animate([
    { opacity: 0, strokeDashoffset: '100' },
    { opacity: 1, offset: .09 },
    { strokeDashoffset: '0', opacity: 1, offset: .65 },
    { strokeDashoffset: '0', opacity: 0 },
  ], { delay: duration(delay), duration: duration(315), easing: 'ease-out' })
  draw.id = 'boardMotion'
  draw.onfinish = draw.oncancel = () => svg.remove()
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
    const table = layer.closest('.table')
    const card = layer.parentElement
    const to = visibleBox(card)
    if (!table || !to || !card || document.documentElement.classList.contains('still')) return
    const from = sourceBox(table, source, archives)
    if (!from) return edges(layer, 'advancement')

    // Join the nearest edge clear of the inspect button. Ice mirrors
    // the edge strokes vertically to finish at its exposed counter.
    const sx = midX(from), sy = midY(from)
    const right = sx > midX(to)
    const x = right ? to.right + 1 : to.left - 1
    const y = to.top + to.height * (card.closest('.icebank') ? .7 : .3)
    const elbow = x + Math.sign(sx - x) * Math.min(28, Math.abs(x - sx) / 3)
    const path = Math.abs(x - sx) > Math.abs(y - sy)
      ? `M${sx} ${sy} L${elbow} ${y} H${x}`
      : `M${sx} ${sy} L${x} ${y}`
    const svg = document.createElementNS(svgNS, 'svg')
    svg.classList.add('advanceTrail')
    svg.setAttribute('aria-hidden', 'true')
    // Removing an overlapping trail directly from the table can make Chrome
    // restyle the whole board. Share one parent without adding a layout box.
    let routes = table.querySelector<HTMLElement>(':scope > .advanceTrails')
    if (!routes) {
      routes = document.createElement('div')
      routes.className = 'advanceTrails'
      routes.style.display = 'contents'
      table.append(routes)
    }
    routes.append(svg)
    const moves: Animation[] = []
    trace(svg, moves, path, 0, 207)
    trails.add(finishDeparture(svg, moves))
    edges(layer, 'advancement', 136, right ? 'right' : 'left')
  })
  trails.add(() => cancelAnimationFrame(frame))
}

function remove(el: Element) {
  for (const a of el.getAnimations({ subtree: true })) a.cancel()
  el.remove()
}

// Only one value per kind. Three quick +1s read as +1 ×3, distinct
// from placing three at once. Never net an increase against a payment.
export class CounterMotion {
  private active = new Map<string, Circuit>()
  private stopPurge?: () => void

  clear() {
    this.stopPurge?.()
    this.stopPurge = undefined
    for (const { layer, trails } of this.active.values()) {
      trails?.()
      remove(layer)
    }
    this.active.clear()
  }

  recentAdvance(uid?: string) {
    const stamp = uid && this.active.get(uid)?.stamps.get('advancement')
    if (stamp && stamp.amount > 0 && performance.now() - stamp.at < rapidMs)
      return signed(stamp.amount, stamp.repeats)
  }

  show(targets: BoardChange[], archives: Face[]) {
    if (targets.length) {
      this.stopPurge?.()
      this.stopPurge = undefined
    }
    for (const [uid, { layer, trails }] of this.active) {
      if (!layer.isConnected) {
        trails?.()
        remove(layer)
        this.active.delete(uid)
      }
    }
    if (document.documentElement.classList.contains('still')) return
    if (targets.some(t => t.purge?.length)) this.stopPurge = showPurge(targets.flatMap(t => t.purge ?? []))
    for (const { counters, uid: surface, hosted, advanceFrom, rootPower } of targets) {
      if (!surface || !counters?.length) continue
      const key = CSS.escape(surface)
      // Attachments share a tab, independent of the host's own counters.
      const uid = hosted ? 'tab:' + surface : surface
      // A resolving run event has a portrait on the ribbon instead
      // of a slot in the rig. Show its credit changes there.
      const card = hosted ? document.querySelector('.table .arena .face[data-uid="' + key + '"] ~ .hostTab')
        : document.querySelector('.table :is(.arena, .pilot) [data-uid="' + key + '"]') ??
          document.querySelector('.table [data-run-source="' + key + '"] .relayArt')
      let circuit = this.active.get(uid)
      if (circuit && circuit.layer.parentElement !== card) {
        circuit.trails?.()
        remove(circuit.layer)
        this.active.delete(uid)
        circuit = undefined
      }
      // The last click can pan a short mat. A live tally follows its
      // card through the pan, even if its center briefly leaves view.
      if (!card || (!circuit && !visibleBox(card))) continue
      if (!circuit) {
        const layer = document.createElement('span')
        layer.className = 'counterCircuit'
        layer.setAttribute('aria-hidden', 'true')
        card.append(layer)
        circuit = { layer, stamps: new Map() }
        this.active.set(uid, circuit)
      }
      const delay = rootPower && !rootPower.from.rezzed ? rootRevealAt : 0
      // Sample a continuing rise before adding the light that surrounds it.
      for (const delta of counters) this.stamp(uid, circuit, delta, advanceFrom ? 175 : delay + 94)
      if (advanceFrom) advanceTrail(circuit, advanceFrom, archives)
      else edges(circuit.layer, counters[0].kind, delay)
    }
  }

  private stamp(uid: string, { layer, stamps }: Circuit, { kind, amount }: CounterDelta, delay: number) {
    const at = performance.now()
    const last = stamps.get(kind)
    const repeats = last && last.amount === amount && at - last.at < rapidMs ? last.repeats + 1 : 1
    const value = signed(amount, repeats)
    const el = last?.el ?? counterStamp(kind, value)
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
      el.remove()
      stamps.delete(kind)
      if (!stamps.size && this.active.get(uid)?.layer === layer) {
        this.active.delete(uid)
        remove(layer)
      }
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
