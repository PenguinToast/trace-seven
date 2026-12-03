import { Component, type RefObject } from 'react'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { settledCenter } from './glide.ts'
import { afterBoardScroll, boardFlash, clearOnInteraction, midX, midY } from './motionElements.ts'
import './iceOrbit.css'

type Props = { row: RefObject<HTMLElement | null>; view: View }
type Origin = { selector: string; old: DOMRect }
type Point = { x: number; y: number }
type Trip = { start: Point; end: Point; scale: number }
const travel = 408

// Copy the seat's visible surface, including counters and sockets. Buttons,
// previews and card handles stay on the real, immediately usable slots.
function tile(wrap: HTMLElement) {
  const piece = document.createElement('span')
  piece.className = 'cardWrap'
  const face = document.createElement('span')
  face.className = 'face'
  piece.append(face)
  for (const part of wrap.querySelectorAll(':scope > .face > :is(.cardart, .cardback, .tokens)'))
    face.append(part.cloneNode(true))
  for (const badge of wrap.querySelectorAll<HTMLElement>(':scope > :is(.hostTab, .choiceBadge)')) {
    const copy = document.createElement('span')
    copy.className = badge.className
    if (badge.dataset.kind) copy.dataset.kind = badge.dataset.kind
    for (const child of badge.children) copy.append(child.cloneNode(true))
    piece.append(copy)
  }
  return piece
}

// Use one moving center for both arcs. Choosing ice spreads a stack out,
// so the two slots can be much closer together by the time the cards land.
function paths(trips: Trip[], width: number, mat: DOMRect) {
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(v, hi))
  // An offscreen card enters at the edge of the board. Keep the crossing
  // in view, even for the leftmost server on a narrow phone.
  function edge(p: Point) {
    return { x: clamp(p.x, mat.left - width / 2, mat.right + width / 2),
      y: clamp(p.y, mat.top - width * .36, mat.bottom + width * .36) }
  }
  const [a, b] = trips.map(t => edge(t.start)), [c, d] = trips.map(t => edge(t.end))
  const vertical = Math.abs(c.x - d.x) < 1
  const bow = vertical ? { x: Math.sign(c.y - d.y) * width * .56, y: 0 }
    : { x: 0, y: -Math.sign(c.x - d.x) * width * .437 }
  const fit = (center: number, lo: number, hi: number, pad: number) =>
    (hi - lo < 2 * pad ? (lo + hi) / 2 : clamp(center, lo + pad, hi - pad)) - center
  const shiftX = fit((a.x + b.x + c.x + d.x) / 4, mat.left, mat.right, width * .55 + Math.abs(bow.x))
  const shiftY = fit((a.y + b.y + c.y + d.y) / 4, mat.top, mat.bottom, width * .41 + Math.abs(bow.y))
  const lerp = (a: number, b: number, t: number) => a + (b - a) * t
  return trips.map(({ scale }, index) => Array.from({ length: 33 }, (_, i) => {
    const t = i / 32, phase = Math.PI * (t - .046 * Math.sin(2 * Math.PI * t))
    const sign = index ? -1 : 1, lift = Math.sin(phase), u = (1 - Math.cos(phase)) / 2
    const advance = (1 - sign * Math.cos(phase)) / 2
    const x = lerp(lerp(a.x, d.x, u), lerp(b.x, c.x, u), advance) + (shiftX + sign * bow.x) * lift
    const y = lerp(lerp(a.y, d.y, u), lerp(b.y, c.y, u), advance) + (shiftY + sign * bow.y) * lift
    const roll = sign * 4.3 * Math.sin(2 * phase)
    const size = lerp(scale, 1, u) + lift * (sign > 0 ? .033 : -.04)
    return { opacity: Math.min(1, (1 - t) * 14),
      transform: `translate(${x}px,${y}px) rotate(${roll}deg) scale(${size})` }
  }))
}

function animateIceSwap(row: HTMLElement, origins: Origin[]) {
  const pieces = origins.flatMap(({ selector, old }) => {
    const card = row.querySelector<HTMLElement>(selector)
    return card ? [{ card, old, wrap: card.parentElement! }] : []
  })
  if (pieces.length !== 2) return
  const mat = row.closest('.arena')!
  const left = row.scrollLeft, top = mat.scrollTop + row.scrollTop
  return afterBoardScroll(pieces.map(p => p.wrap), () => {
    const arena = mat.getBoundingClientRect()
    const visible = (p: Point) => p.x >= arena.left && p.x < arena.right && p.y >= arena.top && p.y < arena.bottom
    // Keep the player's last visible positions when a choice closes. If
    // both were offscreen, bring the origins along with the replay pan.
    const panned = !pieces.some(({ old }) => visible({ x: midX(old), y: midY(old) }))
    const dx = panned ? left - row.scrollLeft : 0
    const dy = panned ? top - mat.scrollTop - row.scrollTop : 0
    const trips = pieces.map(({ card, old, wrap }) => {
      // Slots ignore hover, rotation and any previous glide on the card.
      const slot = wrap.parentElement!
      const end = settledCenter(slot, slot.getBoundingClientRect())
      return { card, wrap, end, start: { x: midX(old) + dx, y: midY(old) + dy }, scale: old.width / slot.offsetWidth }
    })
    if (!trips.some(t => visible(t.end) || visible(t.start))) return
    const width = trips[0].card.offsetHeight
    if (!width) return
    const frames = paths(trips, width, arena)
    const layer = document.createElement('div')
    layer.className = 'iceOrbit icebank'
    layer.inert = true
    layer.setAttribute('aria-hidden', 'true')
    layer.style.setProperty('--h', width + 'px')
    layer.style.clipPath = `inset(${arena.top}px ${innerWidth - arena.right}px ${innerHeight - arena.bottom}px ${arena.left}px)`
    row.closest('.table')!.append(layer)
    const moves: Animation[] = []
    for (const [i, { card, wrap }] of trips.entries()) {
      const piece = tile(wrap)
      layer.append(piece)
      moves.push(piece.animate(frames[i], duration(travel)))
      moves.push(wrap.animate([{ opacity: 0 }, { opacity: 0, offset: .88 }, { opacity: 1, offset: .94 }, { opacity: 1 }], duration(travel)))
      moves.push(boardFlash(card, { color: '#91e2ff', style: 'rim', ms: 365, delay: travel - 20, peak: .1 }))
    }
    for (const move of moves) move.id = 'boardMotion'
    return clearOnInteraction(moves.at(-1)!, () => {
      layer.remove()
      for (const move of moves) move.cancel()
    }, row)
  })
}

// A player can scroll to the second target between decisions. Read both
// positions just before React replaces the cards and collapses the stacks.
// The timeline key remounts this observer on a seek or perspective change.
export class IceOrbit extends Component<Props> {
  private stop?: () => void

  getSnapshotBeforeUpdate(previous: Props) {
    const { row, view } = this.props
    if (view === previous.view || view.winner || !row.current || row.current.closest('.still')) return null
    const swap = boardEvents(previous.view, view).findLast(e => e.kind === 'iceSwap')
    if (!swap || swap.first === swap.second) return null
    return [swap.first, swap.second].flatMap(uid => {
      const selector = '.icebank .face[data-uid="' + CSS.escape(uid) + '"]'
      const old = row.current!.querySelector(selector)?.getBoundingClientRect()
      return old?.width ? [{ selector, old }] : []
    })
  }

  componentDidUpdate(previous: Props, _state: unknown, origins: Origin[] | null) {
    if (this.props.view.logCount !== previous.view.logCount || this.props.view.winner) {
      this.stop?.()
      this.stop = undefined
    }
    if (origins?.length === 2) this.stop = animateIceSwap(this.props.row.current!, origins)
  }

  componentWillUnmount() { this.stop?.() }
  render() { return null }
}
