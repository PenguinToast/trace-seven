import { useLayoutEffect, useRef } from 'react'
import { duration } from '../animationSpeed.ts'
import { revealServer } from './lessonMotion.ts'
import { fitPanel, matSlideTime as ms, type PanelSlot } from './panelMotion.ts'
import { boardPanning, clampPan } from './focus.ts'
import { glide, type Glide } from './glide.ts'
import type { BoardControls } from './useTableControls.ts'

type Slot = { x: number; y: number; width: number; height: number; glide?: Glide }
type Server = Slot & { pieces: Map<HTMLElement, Slot>; cards: number; placeholder: boolean; grouped: boolean }

// Anchor the server at its title end. Measure layout before starting any
// motion, independently of ice rotation, hover and glides in progress.
function layout(site: HTMLElement, corp: boolean, width = site.offsetWidth): Server {
  const height = site.offsetHeight
  const x = width / 2, y = corp ? height : 0
  let cards = 0
  const pieces = new Map<HTMLElement, Slot>()
  for (const frame of site.querySelectorAll<HTMLElement>('.siteFrame, .siteRim')) {
    pieces.set(frame, { x: 0, y: 0, width, height })
  }
  for (const el of site.querySelectorAll<HTMLElement>(
    '.cardWrap, .node > *, .icebank > small, .serverDivider, .sitename > :is(span, small), .siteEdge',
  )) {
    const card = el.classList.contains('cardWrap')
    if (card) cards++
    const w = el.offsetWidth
    if (!w) continue
    const root = card && el.matches('.roots .cardWrap')
    const title = !card && el.matches('.sitename > *')
    const h = title ? 0 : el.offsetHeight
    const size = card || el.matches('.node span') ? h : 1
    if (!size) continue
    // The stack exposes a narrow strip, but the art still has its full
    // width. Track its leading edge when it gains or loses a neighbor.
    const dx = root ? 0 : w / 2
    const dy = root ? corp ? h : 0 : h / 2
    pieces.set(el, {
      x: el.offsetLeft + dx - x, y: title ? 0 : el.offsetTop + dy - y,
      width: el.matches('.serverDivider') ? width : size, height: size,
    })
  }
  return { x: site.offsetLeft + x, y: site.offsetTop + y, width, height, pieces, cards,
    placeholder: site.matches('.addSite'), grouped: site.hasAttribute('data-copy-group') }
}

function appear(el: HTMLElement, time = ms) {
  el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: time, easing: 'ease-out' }).id = 'boardMotion'
}

// Retire just the empty frame. Never keep buttons or private card faces
// alive, or extend the scroll range as the last remote disappears.
function depart(row: HTMLElement, slot: Server, corp: boolean, scroll: number, bounds: Mat['bounds']) {
  const left = slot.x + scroll - slot.width / 2
  const top = slot.y - (corp ? slot.height : 0)
  const right = Math.min(bounds.width, left + slot.width)
  const bottom = Math.min(bounds.height, top + slot.height)
  if (right <= left || bottom <= top) return
  const el = document.createElement('span')
  el.className = 'serverDeparture'
  el.setAttribute('aria-hidden', 'true')
  if (slot.placeholder) el.dataset.placeholder = ''
  Object.assign(el.style, { left: left + 'px', top: top + 'px', width: right - left + 'px', height: bottom - top + 'px' })
  row.append(el)
  const fade = el.animate([{ opacity: .8 }, { scale: '.6 .95', opacity: 0 }], { duration: 145, easing: 'ease-out' })
  fade.id = 'boardMotion'
  fade.onfinish = fade.oncancel = () => el.remove()
}

type Mat = {
  key: string
  timeline: string
  panel?: PanelSlot
  bottom: number
  bounds: { width: number; height: number }
  scroll: number
  scrollTop: number
  sites: Map<HTMLElement, Server>
  rows: Map<HTMLElement, { x: number; y: number; width: number; glide?: Glide }>
}

function cancelMat(row: HTMLElement, mat: Mat) {
  for (const part of mat.rows.values()) part.glide?.move.cancel()
  for (const slot of mat.sites.values()) {
    slot.glide?.move.cancel()
    for (const part of slot.pieces.values()) part.glide?.move.cancel()
  }
  row.querySelectorAll('.serverDeparture').forEach(el => el.remove())
}

// Follow the fan's auto margin. CardRows already covers the vertical
// movement inside the rig when hosting.
function rowLayout(part: HTMLElement) {
  const anchor = part.matches('.hand, .rig') ? part.querySelector<HTMLElement>('.cardWrap') : null
  return {
    x: part.offsetLeft + (anchor?.offsetLeft ?? 0) - part.scrollLeft,
    y: part.offsetTop + (part.matches('.hand') ? anchor?.offsetTop ?? 0 : 0), width: part.clientWidth,
  }
}

function form(el: HTMLElement, site: Server, start: Server | undefined, scroll: number, corp: boolean) {
  // A real remote grows from the install target. Without a placeholder
  // (e.g. on the Runner's mat), open the frame from the edge of the row.
  if (el.dataset.central && el.closest('[data-lesson]')) return revealServer(el, corp)
  const frame = el.querySelector<HTMLElement>('.siteFrame')
  if (!frame) return appear(el)
  site.pieces.get(frame)!.glide = start
    ? glide(frame, undefined, start.x - site.x + scroll, start.y - site.y, ms, start.width / site.width, start.height / site.height)
    : glide(frame, undefined, (corp ? 1 : -1) * site.width / 5, 0, ms, .6, .95)
  if (!start) return appear(el)
  frame.animate([{ borderColor: 'var(--c)' }, {}], { duration: ms }).id = 'boardMotion'
  for (const label of el.querySelectorAll<HTMLElement>('.sitename, .serverDivider, .node, .icebank > small, .siteEdge'))
    appear(label)
}

function settle(row: HTMLElement, old: Mat, next: Mat, corp: boolean) {
  // Teach the spatial change from a hand to a table in a single,
  // gently accelerating move. It never gates the next input.
  const reveal = !old.sites.size && next.sites.size > 0
  const time = reveal ? Math.max(245, Math.min(480, duration(210))) : ms
  const gone = [...old.sites].filter(([el]) => !next.sites.has(el))
  const incoming = [...next.sites].find(([el, site]) => !old.sites.has(el) && !site.placeholder)
  const placeholder = incoming && gone.find(([, site]) => site.placeholder)?.[1]
  const resized = gone.length || [...next.sites].some(([el, site]) =>
    site.width !== old.sites.get(el)?.width || site.cards !== old.sites.get(el)?.cards)
  const scroll = resized ? next.scroll - old.scroll : 0
  // WebKit can clamp the scroll position as a prompt closes, before new
  // ice extends the mat again. Check the old edge as well as the new one.
  const atEdge = next.scrollTop >= next.bottom - 1 ||
    (old.scrollTop >= old.bottom - 1 && next.scrollTop < old.scrollTop)
  const shift = atEdge ? next.scrollTop - old.scrollTop : 0
  // On a compact mat the picker and the growing bank can shift the
  // whole row, hand, rig and turn divider. Keep their spacing in sync.
  for (const [el, part] of next.rows) {
    const prior = old.rows.get(el)
    // CardRows handles sideways movement within a row of unchanged width.
    // When the lesson splits into columns, move the whole fan instead.
    // The upper hand fits the navigation gap independently of game moves.
    if (!prior) continue
    const dx = prior.width === part.width || el.matches('.opponentHand') ? 0 : prior.x - part.x
    part.glide = glide(el, prior.glide, dx, prior.y - part.y + shift, time, 1, 1,
      reveal ? 'cubic-bezier(.32,0,.28,1)' : undefined)
  }
  for (const [, site] of gone)
    if (site !== placeholder) depart(row, site, corp, scroll, next.bounds)
  for (const [el, site] of next.sites) {
    const prior = old.sites.get(el)
    if (prior) {
      site.glide = glide(el, prior.glide, prior.x - site.x + scroll, prior.y - site.y, ms)
      if (site.grouped !== prior.grouped) {
        // Keep a crossing remote in front of the servers it passes. A short
        // edge light marks the two ends of the new seam as the cards settle.
        el.animate([{ zIndex: 2 }, { zIndex: 2 }], { duration: ms }).id = 'boardMotion'
        const frame = el.querySelector<HTMLElement>('.siteFrame')
        if (frame) frame.animate([{}, { borderColor: 'var(--zone)', offset: .55 }, {}],
          { duration: ms * 1.6, easing: 'ease-out' }).id = 'boardMotion'
      }
    } else {
      form(el, site, el === incoming?.[0] ? placeholder : undefined, scroll, corp)
    }
    for (const [piece, slot] of site.pieces) {
      const prev = prior?.pieces.get(piece)
      if (prev) {
        slot.glide = glide(piece, prev.glide, prev.x - slot.x, prev.y - slot.y, ms,
          prev.width / slot.width, prev.height / slot.height)
      } else if (piece.matches('.cardWrap')) {
        // The incoming card has its own flight. Counter the moving
        // row and server so its landing target stays at the final slot.
        const parent = [site.glide, next.rows.get(row)?.glide].filter(
          (g): g is Glide => g?.move.playState === 'running')
        if (parent.length) {
          const x = parent.reduce((n, g) => n - g.x, 0)
          const y = parent.reduce((n, g) => n - g.y, 0)
          slot.glide = glide(piece, undefined, x, y, ms)
          if (slot.glide) slot.glide.move.currentTime = parent[0].move.currentTime
        }
      } else if (prior && piece.matches('.node > *, .icebank > small')) appear(piece)
    }
  }
}

// A hand sliding up can temporarily extend scrollHeight past the bottom
// of the mat. Use its layout slot so a quick reply cannot inherit that gap.
function matBottom(arena: HTMLElement) {
  const hand = arena.querySelector<HTMLElement>(':scope > :is(.hand, .discardHand)')!
  const top = hand.offsetParent === arena ? 0 : arena.offsetTop
  return Math.max(0, hand.offsetTop + hand.offsetHeight - top - arena.clientHeight)
}

// Adding a light to a clock or a subroutine doesn't resize the task.
// Don't interrupt a panel slide or measure the mat as each light fades.
function motionOnly(record: MutationRecord) {
  const el = record.target instanceof Element ? record.target : record.target.parentElement
  if (el?.closest('[data-motion-layer]')) return true
  return record.type === 'childList' && [...record.addedNodes, ...record.removedNodes]
    .every(node => node instanceof Element && node.hasAttribute('data-motion-layer'))
}

export function useServerMotion({ siteRow, menu, timeline, v, stackCopies, chosen, lockdown, current: activeCurrent }: BoardControls) {
  const last = useRef<Mat | undefined>(undefined)
  useLayoutEffect(() => {
    const row = siteRow.current!
    const arena = row.parentElement!
    const scrolled = () => { if (last.current) last.current.scroll = row.scrollLeft }
    const panned = () => { if (last.current) last.current.scrollTop = arena.scrollTop }
    // Rotation can change the desk without changing the menu. Capture
    // its new position, leaving the mat's old coordinates invalidated.
    const resized = () => {
      const old = last.current
      if (!old?.panel) return
      // A finger can still be holding both halves of an Inspect slide.
      // Discard the old offsets together, even before the next decision.
      if (arena.parentElement!.hasAttribute('data-turn-slide')) {
        cancelMat(row, old)
        old.key = ''
      }
      old.panel.stop?.()
      old.panel = fitPanel(arena)
    }
    // A fold can split the mat without changing the window size.
    const folds = [matchMedia('(horizontal-viewport-segments: 2)'), matchMedia('(vertical-viewport-segments: 2)')]
    for (const fold of folds) fold.addEventListener('change', resized)
    row.addEventListener('scroll', scrolled)
    arena.addEventListener('scroll', panned)
    window.addEventListener('resize', resized)
    return () => {
      last.current?.panel?.stop?.()
      row.removeEventListener('scroll', scrolled)
      arena.removeEventListener('scroll', panned)
      window.removeEventListener('resize', resized)
      for (const fold of folds) fold.removeEventListener('change', resized)
    }
  }, [siteRow])
  useLayoutEffect(() => {
    const row = siteRow.current!
    const corp = v.side === 'corp'
    // Selection can change without a snapshot. Let focus and automatic
    // scrolling reach the final target before measuring its new slot.
    let skip = false
    // More options, hints and individual subroutines can change this
    // decision without a new menu. Remeasure before the next paint.
    const observer = new MutationObserver(records => {
      if (records.every(motionOnly)) return
      // Changes confined to the sidebar cannot resize the mat.
      const current = last.current
      if (current?.panel?.sidebar) {
        if (!row.closest('.still')) current.panel = fitPanel(row.parentElement!, current.panel)
        return
      }
      current?.panel?.stop?.()
      measure()
    })
    function measure() {
      if (skip) return
      const still = !!row.closest('.still')
      const arena = row.parentElement!
      const key = arena.clientWidth + '/' + innerHeight + '/' + still
      const old = last.current
      const current = old?.timeline === timeline ? old : undefined
      const previous = current?.key === key ? current : undefined
      // Leave deliberate pans and manual scrolling alone. If the hand was
      // at the edge, keep it there as the panel grows or shrinks. During
      // an interrupted slide the old transform can still extend scrollHeight.
      // A pinned fan doesn't travel with the mat or need a pan to its edge.
      const hand = arena.querySelector(':scope > .hand')
      const pinned = hand && getComputedStyle(hand).position === 'absolute'
      const mobile = !pinned && !row.closest('[data-lesson], .replay, [data-viewing]') && getComputedStyle(arena).overflowY === 'auto'
      const bottom = mobile ? matBottom(arena) : arena.scrollHeight - arena.clientHeight
      if (mobile) clampPan(arena, bottom)
      // If the whole mat fit before a lasting play, keep the Runner's
      // server names in view when the dock takes space above them.
      const keepServers = (lockdown || activeCurrent) && !corp && previous?.scrollTop === 0
      // Hand offsets round to whole pixels. Chasing that last pixel
      // dispatches a scroll that can cancel a flight on a stationary mat.
      if (mobile && previous && !keepServers && previous.scrollTop >= previous.bottom - 2 && !chosen && !v.run &&
          v.phase === 'action' && !boardPanning() && Math.abs(arena.scrollTop - bottom) > 1)
        arena.scrollTop = bottom
      // Read the clip once before the panel moves or any departing frames are appended.
      const next: Mat = { key, timeline, scroll: row.scrollLeft, scrollTop: Math.min(bottom, arena.scrollTop), bottom,
        bounds: { width: row.scrollWidth, height: row.scrollHeight },
        sites: new Map(), rows: new Map() }
      last.current = next
      if (!current || still) old?.panel?.stop?.()
      if (!still) {
        for (const el of row.querySelectorAll<HTMLElement>('.sites > .site')) {
          const width = el.offsetWidth
          if (width) next.sites.set(el, layout(el, corp, width))
        }
        for (const part of arena.querySelectorAll<HTMLElement>(':scope > *')) {
          if ((pinned && part === hand) || !part.offsetHeight) continue
          next.rows.set(part, rowLayout(part))
        }
        next.panel = fitPanel(arena, current?.panel, mobile)
      }
      if (!old) {
        // Fallback fonts can widen servers and wrap the rig onto another
        // row. Don't replay that reflow under the player's next tap.
        if (!still && document.fonts.status === 'loading') void document.fonts.ready.then(() => {
          const mat = last.current
          if (!mat || !row.isConnected) return
          // A prompt may already have updated the mat. Keep its glides.
          for (const [part, slot] of mat.rows) Object.assign(slot, rowLayout(part))
          if (mat !== next) return
          if (next.panel) next.panel = fitPanel(arena)
          for (const el of next.sites.keys()) next.sites.set(el, layout(el, corp))
          next.scroll = row.scrollLeft
          next.bottom = mobile ? matBottom(arena) : arena.scrollHeight - arena.clientHeight
          next.scrollTop = Math.min(next.bottom, arena.scrollTop)
        })
        if (row.closest('[data-lesson]'))
          for (const el of next.sites.keys()) if (el.dataset.central) revealServer(el, corp)
        return
      }
      if (!previous) {
        cancelMat(row, old)
        return
      }
      settle(row, old, next, corp)
    }
    queueMicrotask(() => {
      measure()
      if (skip || !last.current?.panel || row.closest('[data-lesson]')) return
      observer.observe(last.current.panel.task, {
        childList: true, subtree: true, characterData: true, attributeFilter: ['open'],
      })
    })
    return () => {
      skip = true
      observer.disconnect()
      // On a shared mat, remove the translation before panning to the
      // new target. A sidebar has its own stationary layout slot.
      const panel = last.current?.panel
      if (!panel?.sidebar) panel?.stop?.()
    }
  }, [siteRow, menu, timeline, v.side, stackCopies])
}
