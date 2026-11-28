import { useLayoutEffect, useRef } from 'react'
import { glide, type Glide } from './glide.ts'
import type { BoardControls } from './useTableControls.ts'

type Slot = { x: number; y: number; width: number; height: number; glide?: Glide }
type Server = Slot & { pieces: Map<HTMLElement, Slot>; cards: number; placeholder: boolean }

// Anchor the server at its title end. Measure layout before starting any
// motion, independently of ice rotation, hover and glides in progress.
function layout(site: HTMLElement, corp: boolean): Server {
  const width = site.offsetWidth, height = site.offsetHeight
  const x = width / 2, y = corp ? height : 0
  let cards = 0
  const pieces = new Map<HTMLElement, Slot>()
  for (const frame of site.querySelectorAll<HTMLElement>('.siteFrame, .siteRim')) {
    pieces.set(frame, { x: 0, y: 0, width, height })
  }
  for (const el of site.querySelectorAll<HTMLElement>(
    '.cardWrap, .node > *, .icebank > small, .serverDivider, .sitename > *, .siteEdge',
  )) {
    if (el.matches('.cardWrap')) cards++
    const root = el.matches('.roots .cardWrap')
    const title = el.matches('.sitename > *')
    const size = el.matches('.cardWrap, .node span') ? el.offsetHeight : 1
    if (!size) continue
    // The stack exposes a narrow strip, but the art still has its full
    // width. Track its leading edge when it gains or loses a neighbor.
    const dx = root ? 0 : el.offsetWidth / 2
    const dy = root ? corp ? el.offsetHeight : 0 : el.offsetHeight / 2
    pieces.set(el, {
      x: el.offsetLeft + dx - x, y: title ? 0 : el.offsetTop + dy - y,
      width: el.matches('.serverDivider') ? width : size, height: size,
    })
  }
  return { x: site.offsetLeft + x, y: site.offsetTop + y, width, height, pieces, cards, placeholder: site.matches('.addSite') }
}

const ms = 205 // Layout responds to input independently of playback speed.

function appear(el: HTMLElement) {
  el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: ms, easing: 'ease-out' }).id = 'boardMotion'
}

// Retire just the empty frame. Never keep buttons or private card faces
// alive, or extend the scroll range as the last remote disappears.
function depart(row: HTMLElement, slot: Server, corp: boolean, scroll: number) {
  const left = slot.x + scroll - slot.width / 2
  const top = slot.y - (corp ? slot.height : 0)
  const right = Math.min(row.scrollWidth, left + slot.width)
  const bottom = Math.min(row.scrollHeight, top + slot.height)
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
  emptyRig: boolean
  scroll: number
  sites: Map<HTMLElement, Server>
  rows: Map<HTMLElement, { y: number; glide?: Glide }>
}

function form(el: HTMLElement, site: Server, start: Server | undefined, scroll: number, corp: boolean) {
  // A real remote grows from the install target. Without a placeholder
  // (e.g. on the Runner's mat), open the frame from the edge of the row.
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
  const gone = [...old.sites].filter(([el]) => !next.sites.has(el))
  const incoming = [...next.sites].find(([el, site]) => !old.sites.has(el) && !site.placeholder)
  const placeholder = incoming && gone.find(([, site]) => site.placeholder)?.[1]
  const resized = gone.length || [...next.sites].some(([el, site]) =>
    site.width !== old.sites.get(el)?.width || site.cards !== old.sites.get(el)?.cards)
  const scroll = resized ? next.scroll - old.scroll : 0
  // On a compact mat the picker and the growing bank can shift the
  // whole row, hand, rig and turn divider. Keep their spacing in sync.
  for (const [el, part] of next.rows) {
    const prior = old.rows.get(el)
    // Installing the Runner's first card can push the hand down a full
    // card height, even when no server has changed size.
    const moved = resized || (!corp && el.matches('.hand') && old.emptyRig !== next.emptyRig)
    if (prior) part.glide = glide(el, prior.glide, 0, moved ? prior.y - part.y : 0, ms)
  }
  for (const [, site] of gone)
    if (site !== placeholder) depart(row, site, corp, scroll)
  for (const [el, site] of next.sites) {
    const prior = old.sites.get(el)
    if (prior) {
      site.glide = glide(el, prior.glide, prior.x - site.x + scroll, prior.y - site.y, ms)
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

export function useServerMotion({ siteRow, menu, timeline, v }: BoardControls) {
  const last = useRef<Mat | undefined>(undefined)
  useLayoutEffect(() => {
    const row = siteRow.current!
    const scrolled = () => { if (last.current) last.current.scroll = row.scrollLeft }
    row.addEventListener('scroll', scrolled)
    return () => row.removeEventListener('scroll', scrolled)
  }, [siteRow])
  useLayoutEffect(() => {
    const row = siteRow.current!
    const corp = v.side === 'corp'
    // Selection can change without a snapshot. Let focus and automatic
    // scrolling reach the final target before measuring its new slot.
    let skip = false
    queueMicrotask(() => {
      if (skip) return
      const still = !!row.closest('.still, .replay')
      const key = timeline + '/' + row.clientWidth + '/' + innerHeight + '/' + still
      const old = last.current
      const next: Mat = { key, emptyRig: !v.rig.length, scroll: row.scrollLeft, sites: new Map(), rows: new Map() }
      last.current = next
      if (!still) {
        for (const el of row.querySelectorAll<HTMLElement>('.sites > .site'))
          if (el.offsetWidth) next.sites.set(el, layout(el, corp))
        for (const part of row.parentElement!.querySelectorAll<HTMLElement>(':scope > *'))
          next.rows.set(part, { y: part.offsetTop })
      }
      if (!old) return
      if (old.key !== key) {
        for (const part of old.rows.values()) part.glide?.move.cancel()
        for (const slot of old.sites.values()) {
          slot.glide?.move.cancel()
          for (const part of slot.pieces.values()) part.glide?.move.cancel()
        }
        row.querySelectorAll('.serverDeparture').forEach(el => el.remove())
        return
      }
      settle(row, old, next, corp)
    })
    return () => { skip = true }
  }, [siteRow, menu, timeline, v.side])
}
