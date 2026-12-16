import { useLayoutEffect, useRef, type RefObject } from 'react'
import type { BoardPointer, PointerTarget } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { followPointers, pointAt } from '../client.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import './livePointers.css'

// The arena also contains hands, decision controls and previews. Only
// installed slots and existing server labels have a shared public address.
const installed = '.arena :is(.roots, .icebank, .rigCards) .face[data-uid]'
const site = '.arena .site[data-site]:not([data-site="new"])'
const surfaces = installed + ', ' + site + ' :is(.sitename, .roots > .node)'
const percent = (n: number) => Math.max(0, Math.min(100, Math.round(n * 100)))
type Sample = { el: HTMLElement; x?: number; y?: number; tap?: boolean }

function surface(target: EventTarget | null) {
  if (!(target instanceof Element) ||
    target.closest('dialog, .choiceBadge, .cardChip, .runOffer, .peek')) return
  return target.closest<HTMLElement>(surfaces)
}

function location(sample?: Sample): PointerTarget | null {
  if (!sample || document.hidden || document.querySelector('dialog[open]')) return null
  const { el, x, y } = sample
  if (!el.isConnected) return null
  const card = el.dataset.uid
  const id = card ?? el.closest<HTMLElement>(site)?.dataset.site
  if (!id) return null
  const target: PointerTarget = { kind: card ? 'card' : 'server', id, x: 50, y: 50 }
  if (x === undefined || y === undefined) return document.activeElement === el ? target : null
  // Scrolling or a new panel may have put something else under the pointer.
  // Never move the dot to that object without fresh input.
  if (surface(document.elementFromPoint(x, y)) !== el) return null
  if (!el.matches('.node')) {
    const rect = el.getBoundingClientRect()
    target.x = percent((x - rect.left) / rect.width)
    target.y = percent((y - rect.top) / rect.height)
  }
  return target
}

function publish(table: HTMLElement, send: (target: PointerTarget | null) => void) {
  let sample: Sample | undefined
  let sent = false, next = 0
  let mouseX = -1, mouseY = -1
  let timer: ReturnType<typeof setTimeout> | undefined
  function flush() {
    const target = location(sample)
    if (target || sent) {
      send(target)
      next = performance.now() + 140
    }
    sent = !!target
    if (!target || sample?.tap) sample = undefined
    // Refresh a stationary hover so a new viewer or flipped board picks it
    // up. Touch gets one short mark. Lost connections expire at the receiver.
    if (target) timer = setTimeout(flush, sample ? 1400 : 800)
  }
  function update(value?: Sample) {
    if (!value && !sample && !sent) return
    sample = value
    clearTimeout(timer)
    const wait = next - performance.now()
    if (wait > 0) timer = setTimeout(flush, wait)
    else flush()
  }
  const clear = () => update()
  const listeners = new AbortController()
  const opts = { capture: true, passive: true, signal: listeners.signal }
  function pointer(e: PointerEvent) {
    if (!e.isPrimary) return
    const down = e.type === 'pointerdown'
    if (down ? e.button !== 0 : !!e.buttons || e.pointerType === 'touch') return clear()
    // WebKit also dispatches mouse moves when keyboard focus scrolls the
    // mat under a stationary mouse. Keep following the keyboard in that case.
    if (e.pointerType === 'mouse') {
      if (!down && e.clientX === mouseX && e.clientY === mouseY) return
      mouseX = e.clientX
      mouseY = e.clientY
    }
    const el = surface(e.target)
    // A tap can open an inspector before a trailing hover update would run.
    if (down && e.pointerType !== 'mouse') next = 0
    update(el && table.contains(el) ? { el, x: e.clientX, y: e.clientY, tap: e.pointerType !== 'mouse' } : undefined)
  }
  document.addEventListener('pointermove', pointer, opts)
  document.addEventListener('pointerdown', pointer, opts)
  table.addEventListener('pointerleave', e => {
    if (e.target === table && e.pointerType === 'mouse') clear()
  }, opts)
  document.addEventListener('focusin', e => {
    const el = surface(e.target)
    if (!el || !table.contains(el)) clear()
    else if (el.matches(':focus-visible')) update({ el })
  }, opts)
  document.addEventListener('focusout', () => {
    if (sample && sample.x === undefined) clear()
  }, opts)
  document.addEventListener('pointercancel', clear, opts)
  document.addEventListener('visibilitychange', clear, opts)
  window.addEventListener('blur', clear, { signal: listeners.signal })
  window.addEventListener('scroll', () => { if (sample?.x !== undefined) clear() }, opts)
  return () => {
    listeners.abort()
    clearTimeout(timer)
    if (sent) send(null)
  }
}

// Place the passive overlay inside the target. Native transforms, clipping
// and stack order follow this viewer's layout without scrolling or focusing it.
function marker(table: HTMLElement, side: Side) {
  const ring = document.createElement('i')
  ring.className = 'livePointer'
  ring.setAttribute('aria-hidden', 'true')
  ring.dataset.side = side
  const dot = ring.appendChild(document.createElement('i'))
  dot.className = 'liveDot'
  let expiry: ReturnType<typeof setTimeout> | undefined
  let since = 0
  return (target: PointerTarget | null, end = false) => {
    clearTimeout(expiry)
    if (!target) {
      // A tap followed immediately by a dialog still needs a visible beat.
      const remaining = since + 380 - performance.now()
      if (!end && remaining > 0) expiry = setTimeout(() => ring.remove(), remaining)
      else ring.remove()
      return
    }
    const id = CSS.escape(target.id)
    const el = table.querySelector(target.kind === 'card'
      ? installed + '[data-uid="' + id + '"]' : site + '[data-site="' + id + '"] .sitename')
    if (!el) return ring.remove()
    ring.dataset.kind = target.kind
    ring.dataset.target = target.id
    // Ice buttons are rotated 90° clockwise on both sides of the table.
    const ice = !!el.closest('.icebank')
    // Use the ring's dimensions so the transition stays on the compositor
    // and follows resizing without measuring any cards.
    dot.style.transform = `translate(${ice ? target.y : target.x}cqw, ${ice ? 100 - target.x : target.y}cqh)`
    if (el !== ring.parentElement) {
      el.append(ring)
      since = performance.now()
    }
    expiry = setTimeout(() => ring.remove(), 3500)
  }
}

export function useLivePointers(match: TableProps, controls: TableControls, root: RefObject<HTMLDivElement | null>) {
  const { snap, waiting, review, editor } = match
  const { id, revision, winner } = snap.brief
  const active = !!snap.livePointers && !snap.admin && !waiting && !review && !editor && !winner
  const side = snap.spectator ? undefined : snap.brief.side
  const { board, popup } = controls
  const privatePick = board.chosen && board.v[board.v.side].hand.includes(board.chosen)
  const share = active && !!side && !privatePick && !board.drag && !controls.zone && !board.reading && !popup && !snap.rewind
  const receive = useRef<(pointer: BoardPointer) => void>(undefined)

  useLayoutEffect(() => {
    if (!active || !root.current) return
    const corp = marker(root.current, 'corp'), runner = marker(root.current, 'runner')
    receive.current = pointer => {
      if (pointer.match !== id || pointer.revision !== revision || pointer.side === side) return
      if (pointer.side === 'corp') corp(pointer.target)
      if (pointer.side === 'runner') runner(pointer.target)
    }
    return () => {
      receive.current = undefined
      corp(null, true)
      runner(null, true)
    }
  }, [active, id, revision, side, root])
  useLayoutEffect(() => {
    if (share && root.current)
      return publish(root.current, target => pointAt({ match: id, revision, target }))
  }, [share, id, revision, root])
  useLayoutEffect(() => {
    if (active) return followPointers(id, pointer => receive.current?.(pointer))
  }, [active, id])
}
