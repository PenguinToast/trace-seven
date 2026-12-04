import { useLayoutEffect, useRef, type MouseEvent, type PointerEvent as Start } from 'react'
import { flushSync } from 'react-dom'
import type { BoardControls } from './useTableControls.ts'
import { rememberBoard } from './focus.ts'
import './drag.css'

// Keep an offscreen server (including New remote) reachable without
// releasing the card. Stop sampling when the row reaches its limit.
function pan(el: HTMLElement, p: PointerEvent, horizontal: boolean, limit?: DOMRect) {
  const r = el.getBoundingClientRect()
  if (p.clientX < r.left || p.clientX > r.right || p.clientY < r.top || p.clientY > r.bottom) return false
  const edge = horizontal ? 23 : 30
  const before = horizontal ? p.clientX - r.left : p.clientY - r.top
  const after = horizontal ? r.right - p.clientX : r.bottom - p.clientY
  let step = Math.round((Math.min(before, edge) - Math.min(after, edge)) / 3)
  if (limit) step = step > 0
    ? Math.min(step, Math.max(0, limit.bottom - r.bottom))
    : Math.max(step, Math.min(0, limit.top - r.top))
  if (!step) return false
  const hit = document.elementFromPoint(p.clientX, p.clientY)
  // A strip of ice can be smaller than the edge scroll zone. Once a host
  // is under the pointer, finish sliding it into view horizontally, but
  // never scroll a different copy under a finger waiting to release.
  const host = hit?.closest('[data-ice-host], [data-rig-host]')
  if (host) {
    if (!horizontal) return false
    const b = host.getBoundingClientRect()
    step = step > 0 ? Math.min(step, Math.max(0, b.right - r.right)) : Math.max(step, Math.min(0, b.left - r.left))
  }
  // A server spans the column. Its row has extra vertical padding for
  // protruding tabs. Don't pan a valid drop into that empty gutter when
  // the player holds a finger near the edge of a short viewport.
  if (!horizontal) {
    const site = hit?.closest('.site[data-drop]')
    if (site && el.contains(site)) {
      const bounds = site.getBoundingClientRect()
      const nextY = p.clientY + step
      if (nextY < bounds.top || nextY >= bounds.bottom) {
        // Add and the optional trash action can reach beyond the frame.
        // They must still scroll into view, even on a very short table.
        const tab = Array.from(site.querySelectorAll('.siteEdge > *')).some(el => {
          const b = el.getBoundingClientRect()
          return p.clientX >= b.left && p.clientX < b.right && nextY >= b.top && nextY < b.bottom
        })
        if (!tab) return false
      }
    }
  }
  const axis = horizontal ? 'scrollLeft' : 'scrollTop'
  const was = el[axis]
  el[axis] += step
  return was !== el[axis]
}

// One pointer path for mouse, pen and touch. Capture only after movement
// so that ordinary clicks, scrolling and held card previews stay native.
export function useCardDrag(controls: BoardControls) {
  const active = useRef<(() => void) | undefined>(undefined)
  const pressedButton = useRef<Element | null>(null)
  const consumed = useRef(false)
  const { v, disabled, setDrag, select, preview, siteRow, playAt, chooseInstall, actions } = controls
  useLayoutEffect(() => () => {
    if (active.current) {
      consumed.current = true
      active.current()
    }
  }, [v, controls.decisionId, disabled, actions])

  function onPointerDown(e: Start<HTMLElement>) {
    if (!e.isPrimary || e.button !== 0 || active.current) return
    consumed.current = false
    const target = e.target as HTMLElement
    pressedButton.current = target.closest('button')
    const origin = target.closest<HTMLElement>('.face[data-draggable]')
    if (!origin || disabled || e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) return
    const uid = origin.dataset.uid!
    const face = v[v.side].hand.find(f => f.uid === uid) ?? v.rig.find(f => f.uid === uid)
    const art = origin.querySelector<HTMLImageElement>('img.cardart')
    if (!face || !art) return
    const mat = e.currentTarget, start = e.nativeEvent
    const touch = start.pointerType === 'touch'
    const threshold = touch ? 10 : 6
    const handFits = touch && origin.closest('.hand:not([data-more-left], [data-more-right])')
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    let image: HTMLImageElement | undefined, over: HTMLElement | undefined
    let restore: (() => void) | undefined
    let point = start, frame = 0
    function aim(p: PointerEvent) {
      const hit = document.elementFromPoint(p.clientX, p.clientY)?.closest<HTMLElement>('[data-drop]')
      const target = hit && mat.contains(hit) ? hit : undefined
      if (target === over) return
      over?.classList.remove('dragOver')
      over = target
      over?.classList.add('dragOver')
      image?.toggleAttribute('data-valid', !!over)
      const site = over?.closest<HTMLElement>('.site')
      if (site) preview.show({ currentTarget: site })
      else preview.clear()
    }
    function track() {
      const row = siteRow.current
      const zone = row?.querySelector('[data-drop]') ? row : mat.querySelector<HTMLElement>('.rig')
      const across = zone?.querySelector('.sites [data-drop], [data-rig-host]') && pan(zone, point, true)
      const vertical = pan(mat, point, false, zone?.getBoundingClientRect()) || (zone && pan(zone, point, false))
      aim(point)
      frame = across || vertical ? requestAnimationFrame(track) : 0
    }
    function finish() {
      events.abort()
      active.current = undefined
      if (!image) return
      cancelAnimationFrame(frame)
      image.remove()
      delete origin!.dataset.dragging
      over?.classList.remove('dragOver')
      preview.clear()
      if (mat.hasPointerCapture(start.pointerId)) mat.releasePointerCapture(start.pointerId)
      setDrag('')
    }
    // Only a canceled drag should return from an edge pan. A drop or
    // a new decision owns its own framing.
    function cancel() {
      finish()
      restore?.()
    }
    active.current = finish
    window.addEventListener('pointermove', p => {
      if (p.pointerId !== start.pointerId) return
      if (!p.buttons || document.querySelector('dialog[open]')) return finish()
      if (!image) {
        const dx = p.clientX - start.clientX, dy = p.clientY - start.clientY
        if (Math.hypot(dx, dy) <= threshold) return
        consumed.current = true
        if (touch) {
          // A sideways swipe is never a tap. In a fitted hand, let it
          // turn into a drag once the finger actually moves up.
          if (handFits) {
            if (dy >= threshold) return finish()
            if (dy > -threshold) return
          } else if (-dy <= Math.abs(dx)) return finish()
        }
        restore = rememberBoard(mat.closest<HTMLElement>('.table')!)
        mat.setPointerCapture(p.pointerId)
        image = new Image()
        image.className = 'dragFace ' + v.side
        image.alt = ''
        image.src = art.src
        image.style.width = Math.min(80, art.clientWidth) + 'px'
        document.body.append(image)
        origin.dataset.dragging = ''
        // Publish legal targets before hit testing even a single fast move.
        flushSync(() => setDrag(uid))
      }
      point = p
      const offset = touch ? 28 : 12
      image.style.transform = `translate(${p.clientX}px, ${p.clientY + offset}px) translateX(-50%)`
      if (!frame) frame = requestAnimationFrame(track)
    }, options)
    window.addEventListener('pointerup', p => {
      if (p.pointerId !== start.pointerId) return
      if (!image) return finish()
      // Recheck the actual release point. Crossing a valid target and
      // dropping outside it must never spend a click.
      aim(p)
      const a = actions.find(a => a.card === uid && a.key === over?.dataset.drop)
      if (!a) return cancel()
      const iceHost = over?.dataset.iceHost
      const rigHost = over?.dataset.rigHost
      const box = image.getBoundingClientRect()
      finish()
      if (iceHost) {
        if (a.iceHosts?.includes(iceHost)) controls.pressed(a.key, false, { iceHost }, box)
        return
      }
      if (rigHost) {
        if (a.rigHosts?.some(h => h.uid === rigHost)) controls.pressed(a.key, false, { rigHost }, box)
        return
      }
      if (a.server || a.replaces?.length) select(face)
      if (over?.matches('.manageInstall')) chooseInstall(a)
      else playAt(a, over?.dataset.site, box)
    }, options)
    window.addEventListener('pointercancel', p => { if (p.pointerId === start.pointerId) cancel() }, options)
    mat.addEventListener('lostpointercapture', p => { if (p.target === mat) cancel() }, options)
    window.addEventListener('pointerdown', finish, options)
    window.addEventListener('blur', cancel, { signal: events.signal })
    window.addEventListener('keydown', p => {
      if (image && p.key === 'Escape') { p.preventDefault(); p.stopPropagation() }
      cancel()
    }, options)
  }
  function onClickCapture(e: MouseEvent) {
    // Pressing a socket and releasing on neighboring ice clicks their
    // common ancestor in the browser. That must never start a run.
    if (e.detail && (consumed.current || (pressedButton.current && !pressedButton.current.contains(e.target as Node)))) {
      e.preventDefault()
      e.stopPropagation()
    }
  }
  return { onPointerDown, onClickCapture }
}
