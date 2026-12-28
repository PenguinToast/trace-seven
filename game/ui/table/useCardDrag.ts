import { rigCard } from '../../engine/visitRig.ts'
import { useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent as Start } from 'react'
import { flushSync } from 'react-dom'
import { paneBounds } from '../paneBounds.ts'
import type { BoardControls } from './useTableControls.ts'
import { rememberBoard } from './focus.ts'
import { rigDrag, rigKeys, type RigPreview } from './rigDrag.ts'
import './drag.css'

// A plain mouse wheel can browse a wide row on a fixed mat. Keep native
// scrolling when either area also needs to move vertically.
function wheelRow(e: WheelEvent) {
  if (!e.cancelable || e.defaultPrevented || e.deltaX || !e.deltaY ||
    e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) return
  const row = (e.target as Element).closest<HTMLElement>('.hand, .rig, .serverrow, .discardScroll')
  if (!row || row.scrollWidth <= row.clientWidth + 1) return
  const vertical = (el: HTMLElement) => el.scrollHeight > el.clientHeight + 1 && getComputedStyle(el).overflowY === 'auto'
  if (vertical(row) || vertical(e.currentTarget as HTMLElement)) return
  const unit = e.deltaMode === WheelEvent.DOM_DELTA_PAGE ? row.clientWidth : e.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1
  const start = row.scrollLeft
  row.scrollLeft += e.deltaY * unit
  if (row.scrollLeft !== start) e.preventDefault()
}

const dragThreshold = (p: PointerEvent) => p.pointerType === 'touch' ? 10 : 6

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
  const host = hit?.closest('[data-ice-host], [data-rig-host], [data-root-host], [data-program-target]')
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
export function useCardDrag(controls: BoardControls, arrange: (preview?: RigPreview) => void) {
  const active = useRef<(() => void) | undefined>(undefined)
  const press = useRef<{ start: PointerEvent; button: Element | null } | null>(null)
  const consumed = useRef(false)
  const ref = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    const mat = ref.current!
    const wheel = (e: WheelEvent) => {
      // Releasing after scrolling a few pixels can still click the same
      // server. Only a fresh press should be able to start a run.
      if (e.deltaX || e.deltaY) consumed.current = true
      wheelRow(e)
    }
    mat.addEventListener('wheel', wheel, { passive: false })
    return () => mat.removeEventListener('wheel', wheel)
  }, [])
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
    press.current = { start: e.nativeEvent, button: target.closest('button') }
    const origin = target.closest<HTMLElement>('.face, .rigLabel')
    if (!origin || e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) return
    const reorder = rigDrag(origin, controls.orderRig, arrange)
    const playable = !disabled && origin.hasAttribute('data-draggable')
    if (!reorder && !playable) return
    const uid = reorder?.uid ?? origin.dataset.uid!
    const face = v[v.side].hand.find(f => f.uid === uid) ?? rigCard(v, uid)
    const art = origin.querySelector<HTMLImageElement>('img.cardart')
    if (!face || (!art && !reorder)) return
    const mat = e.currentTarget, start = e.nativeEvent
    const touch = start.pointerType === 'touch'
    const threshold = dragThreshold(start)
    const handFits = touch && origin.closest('.hand:not([data-more-left], [data-more-right])')
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    let image: HTMLElement | undefined, over: HTMLElement | undefined
    let label: HTMLElement | undefined
    let restore: (() => void) | undefined
    let point = start, frame = 0, sorting = false
    function aim(p: PointerEvent) {
      sorting = !!reorder?.aim(p)
      const hit = playable && !sorting && document.elementFromPoint(p.clientX, p.clientY)?.closest<HTMLElement>('[data-drop]')
      const target = hit && mat.contains(hit) ? hit : undefined
      image?.toggleAttribute('data-valid', !!target || !!sorting)
      // Keep the action and exact copy visible above the finger, including
      // when the only exposed part of a stacked program is a narrow strip.
      if (target !== over) {
        const caption = target?.dataset.dropLabel ??
          (target?.matches('.rig:has([data-program-target]) .playDrop') ? target.textContent : undefined)
        if (caption) {
          if (!label) {
            label = document.createElement('span')
            label.className = 'programDropLabel ' + v.side
            label.setAttribute('aria-hidden', 'true')
            document.body.append(label)
          }
          label.textContent = caption
          label.toggleAttribute('data-replace', !!target?.dataset.programTarget)
        } else {
          label?.remove()
          label = undefined
        }
      }
      if (label) {
        const bounds = paneBounds(new DOMRect(p.clientX, p.clientY))
        label.style.maxWidth = Math.min(300, bounds.right - bounds.left) + 'px'
        const { offsetWidth: w, offsetHeight: h } = label
        const x = Math.max(bounds.left, Math.min(p.clientX - w / 2, bounds.right - w))
        const gap = touch ? 38 : 20
        const above = p.clientY - gap - h
        const card = target?.closest('.cardWrap')?.getBoundingClientRect()
        const clear = card && Math.min(above, card.top - 6 - h)
        const y = clear !== undefined && clear >= bounds.top ? clear
          : above >= bounds.top ? above : Math.min(p.clientY + gap, bounds.bottom - h)
        label.style.transform = `translate(${x}px, ${y}px)`
      }
      if (target === over) return
      over?.classList.remove('dragOver')
      over = target
      over?.classList.add('dragOver')
      const site = over?.closest<HTMLElement>('.site')
      if (site && !over?.dataset.rootHost) preview.show({ currentTarget: site })
      else preview.clear()
    }
    function track() {
      const row = siteRow.current
      const rig = mat.querySelector<HTMLElement>('.rig')
      const rigAim = rig && (reorder || rig.querySelector('[data-program-target]')) && point.clientY >= rig.getBoundingClientRect().top
      const zone = row?.querySelector('[data-drop]') && !rigAim ? row : rig
      const across = zone?.querySelector('.sites [data-drop], [data-rig-host], [data-program-target]') && pan(zone, point, true)
      const newRow = rig?.querySelector('.rigNewRow[data-landing]')
      const vertical = !newRow && (pan(mat, point, false, zone?.getBoundingClientRect()) || (zone && pan(zone, point, false)))
      aim(point)
      frame = across || vertical ? requestAnimationFrame(track) : 0
    }
    function finish() {
      events.abort()
      active.current = undefined
      if (!image) return
      cancelAnimationFrame(frame)
      image.remove()
      label?.remove()
      reorder?.clear()
      delete mat.dataset.dragActive
      delete origin!.dataset.dragging
      over?.classList.remove('dragOver')
      preview.clear()
      if (mat.hasPointerCapture(start.pointerId)) mat.releasePointerCapture(start.pointerId)
      if (playable) setDrag('')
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
      if (!p.buttons || document.querySelector('dialog[open]')) return cancel()
      if (!image) {
        const dx = p.clientX - start.clientX, dy = p.clientY - start.clientY
        if (Math.hypot(dx, dy) <= threshold) return
        consumed.current = true
        if (touch) {
          // A sideways swipe is never a tap. In a fitted hand, let it
          // turn into a drag once the finger actually moves up.
          if (reorder) {
            // Leave vertical swipes to the mat. Once a sideways drag starts
            // it can cross rows. Run cards also keep their upward gesture.
            if (!reorder.header && (!playable || dy > 0) && Math.abs(dy) > Math.abs(dx)) return finish()
          } else if (handFits) {
            if (dy >= threshold) return finish()
            if (dy > -threshold) return
          } else if (-dy <= Math.abs(dx)) return finish()
        }
        restore = rememberBoard(mat.closest<HTMLElement>('.table')!)
        mat.setPointerCapture(p.pointerId)
        image = (art ?? (reorder?.header ? origin : origin.querySelector('.cardback')!)).cloneNode(true) as HTMLElement
        image.removeAttribute('tabindex')
        image.classList.remove('cardart')
        image.classList.add('dragFace', reorder ? 'runner' : v.side)
        image.setAttribute('aria-hidden', 'true')
        if (!reorder?.header) image.style.width = Math.min(80, art?.clientWidth ?? origin.clientWidth) + 'px'
        document.body.append(image)
        mat.dataset.dragActive = ''
        origin.dataset.dragging = ''
        // Publish legal targets before hit testing even a single fast move.
        if (playable) flushSync(() => setDrag(uid))
      }
      point = p
      const lift = reorder ? `translate(-50%, -${touch ? 92 : 70}%) rotate(-4deg)` : `translate(-50%, ${touch ? 28 : 12}px)`
      image.style.transform = `translate(${p.clientX}px, ${p.clientY}px) ${lift}`
      if (!frame) frame = requestAnimationFrame(track)
    }, options)
    window.addEventListener('pointerup', p => {
      if (p.pointerId !== start.pointerId) return
      if (!image) return finish()
      // Recheck the actual release point. Crossing a valid target and
      // dropping outside it must never spend a click.
      aim(p)
      const a = actions.find(a => a.card === uid && a.key === over?.dataset.drop)
      if (!a) {
        if (!sorting || !reorder) return cancel()
        reorder.drop(image.getBoundingClientRect())
        return finish()
      }
      const iceHost = over?.dataset.iceHost
      const rigHost = over?.dataset.rigHost
      const program = over?.dataset.programTarget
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
      if (program) {
        if (a.programTargets?.includes(program)) controls.pressed(a.key, false, { reviewPrograms: program }, box)
        return
      }
      if (a.server || a.replaces?.length) select(face)
      if (over?.matches('.manageInstall')) chooseInstall(a)
      else playAt(a, over?.dataset.site, box)
    }, options)
    window.addEventListener('pointercancel', p => { if (p.pointerId === start.pointerId) cancel() }, options)
    // A wheel or trackpad can move a different server under a held card
    // without a pointermove. Keep the highlight in step with the drop.
    mat.addEventListener('scroll', () => { if (image && !frame) aim(point) }, options)
    mat.addEventListener('lostpointercapture', p => {
      if (p.target === mat && p instanceof PointerEvent && p.pointerId === start.pointerId) cancel()
    }, options)
    if (reorder) window.addEventListener('resize', cancel, options)
    window.addEventListener('pointerdown', cancel, options)
    window.addEventListener('blur', cancel, { signal: events.signal })
    window.addEventListener('keydown', p => {
      if (image && p.key === 'Escape') { p.preventDefault(); p.stopPropagation() }
      cancel()
    }, options)
  }
  function onPointerMove(e: Start<HTMLElement>) {
    // A swipe across the same server or card can still produce a click,
    // even when the row has no more room to scroll.
    const start = press.current?.start
    if (!start || consumed.current || !e.buttons || start.pointerId !== e.pointerId) return
    if (Math.hypot(e.clientX - start.clientX, e.clientY - start.clientY) > dragThreshold(start)) consumed.current = true
  }
  function onClickCapture(e: MouseEvent) {
    // Pressing a socket and releasing on neighboring ice clicks their
    // common ancestor in the browser. That must never start a run.
    const button = press.current?.button
    if (e.detail && (consumed.current || (button && !button.contains(e.target as Node)))) {
      e.preventDefault()
      e.stopPropagation()
    }
  }
  return { ref, onPointerDown, onPointerMove, onClickCapture, onKeyDown: (e: KeyboardEvent) => rigKeys(e, controls.orderRig) }
}
