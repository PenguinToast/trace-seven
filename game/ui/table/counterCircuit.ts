import { duration } from '../animationSpeed.ts'
import { counterIcon } from '../cards/CardTokens.tsx'
import type { BoardChange, CounterDelta } from './boardChanges.ts'
import { svgNS, visibleBox } from './motionElements.ts'
import './counterCircuit.css'

type Stamp = { amount: number; repeats: number; at: number; el: HTMLElement }
type Circuit = { layer: HTMLElement; stamps: Map<string, Stamp> }
const rapidMs = 550

function signed(amount: number, repeats: number) {
  const value = (amount > 0 ? '+' : '−') + Math.abs(amount)
  return repeats === 1 ? value : value + ' ×' + repeats
}

// Both halves light up toward the counter corner. Normalized coordinates
// keep the paths on the card during hover, scroll and ice rotation.
function edges(layer: HTMLElement, kind: string) {
  const svg = document.createElementNS(svgNS, 'svg')
  svg.setAttribute('viewBox', '0 0 100 100')
  svg.setAttribute('preserveAspectRatio', 'none')
  svg.dataset.stat = kind
  for (const d of ['M0 6 Q0 0 6 0 H94 Q100 0 100 6 V94', 'M0 6 V94 Q0 100 6 100 H94 Q100 100 100 94']) {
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
  ], { duration: duration(315), easing: 'ease-out' })
  draw.id = 'boardMotion'
  draw.onfinish = draw.oncancel = () => svg.remove()
}

function badge(kind: string, text: string) {
  const el = document.createElement('span')
  el.className = 'counterStamp'
  el.dataset.stat = kind
  el.append(counterIcon(kind), text)
  return el
}

function remove(el: Element) {
  for (const a of el.getAnimations({ subtree: true })) a.cancel()
  el.remove()
}

// Only one value per kind. Three quick +1s read as +1 ×3, distinct
// from placing three at once. Never net an increase against a payment.
export class CounterMotion {
  private active = new Map<string, Circuit>()

  clear() {
    for (const { layer } of this.active.values()) remove(layer)
    this.active.clear()
  }

  recentAdvance(uid?: string) {
    const stamp = uid && this.active.get(uid)?.stamps.get('advancement')
    if (stamp && stamp.amount > 0 && performance.now() - stamp.at < rapidMs)
      return signed(stamp.amount, stamp.repeats)
  }

  show(targets: BoardChange[]) {
    for (const [uid, { layer }] of this.active) {
      if (!layer.isConnected) {
        remove(layer)
        this.active.delete(uid)
      }
    }
    if (document.documentElement.classList.contains('still')) return
    for (const { counters, uid } of targets) {
      if (!uid || !counters?.length) continue
      const card = document.querySelector('.table :is(.arena, .pilot) [data-uid="' + CSS.escape(uid) + '"]')
      if (!card || !visibleBox(card)) continue
      let circuit = this.active.get(uid)
      if (!circuit) {
        const layer = document.createElement('span')
        layer.className = 'counterCircuit'
        layer.setAttribute('aria-hidden', 'true')
        card.append(layer)
        circuit = { layer, stamps: new Map() }
        this.active.set(uid, circuit)
      }
      edges(circuit.layer, counters[0].kind)
      for (const delta of counters) this.stamp(uid, circuit, delta)
    }
  }

  private stamp(uid: string, { layer, stamps }: Circuit, { kind, amount }: CounterDelta) {
    const at = performance.now()
    const last = stamps.get(kind)
    const repeats = last && last.amount === amount && at - last.at < rapidMs ? last.repeats + 1 : 1
    if (last) remove(last.el)
    const el = badge(kind, signed(amount, repeats))
    stamps.set(kind, { amount, el, repeats, at })
    layer.append(el)
    const rise = el.animate([
      { opacity: last ? 1 : 0, translate: last ? '0 0' : '0 5px' },
      { opacity: 1, translate: '0 0', scale: 1.08, offset: .13 },
      { scale: 1, offset: .26 },
      { opacity: 1, translate: '0 0', offset: .78 },
      { opacity: 0, translate: '0 -6px' },
    ], { duration: duration(505) + 155, delay: last ? 0 : duration(94), fill: 'backwards' })
    rise.id = 'boardMotion'
    rise.onfinish = rise.oncancel = () => {
      if (stamps.get(kind)?.el !== el) return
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
  el.append(badge('advancement', change), badge('advancement', String(total)))
  return el
}
