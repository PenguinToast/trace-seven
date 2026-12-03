import { useLayoutEffect, useRef, type RefObject } from 'react'
import { duration } from '../animationSpeed.ts'
import type { BoardControls } from './useTableControls.ts'
import type { ChoiceLink } from './choiceLinks.ts'
import { hostedSelector, midX, svgNS, visibleBox } from './motionElements.ts'
import { afterBoardScroll } from './motionLifecycle.ts'

function linkedEnd(target: EventTarget | null) {
  if (!(target instanceof Element) || target.closest('dialog')) return
  // A server choice lights up from the title or empty server. Its cards
  // can each have unrelated links of their own.
  const end = target.closest<HTMLElement>('[data-choice], [data-choice-end], .cardWrap, .hostTab')
  return end?.dataset.choice ?? end?.dataset.choiceEnd ?? (end?.dataset.hosting ? end : undefined)
}

function echo(table: HTMLElement, links: ChoiceLink[], pulse: boolean) {
  const svg = document.createElementNS(svgNS, 'svg')
  svg.classList.add('choiceEcho')
  svg.setAttribute('aria-hidden', 'true')
  const reduced = document.documentElement.classList.contains('still')
  const ends = new Map<HTMLElement, SVGCircleElement>()
  const paths: { from: HTMLElement; to: HTMLElement; path: SVGPathElement }[] = []
  function endpoint(key?: string, source = false) {
    if (!key) return
    const el = table.querySelector<HTMLElement>('[data-choice-end="' + CSS.escape(key) + '"]') ??
      table.querySelector<HTMLElement>(hostedSelector(key)) ??
      (source ? table.querySelector<HTMLElement>('[data-choice="rail"]') : null)
    if (!el) return
    el.dataset.linked = ''
    const tip = el.querySelector<HTMLElement>(':scope > .choiceBadge, :scope > .roots .node > .choiceBadge') ?? el
    if (!ends.has(tip)) {
      const ring = document.createElementNS(svgNS, 'circle')
      ring.setAttribute('r', '3')
      ring.setAttribute('fill', '#0d2234')
      svg.append(ring)
      ends.set(tip, ring)
    }
    return tip
  }
  for (const link of links) {
    const from = endpoint(link.from.key, true), to = endpoint(link.to.key)
    if (!from || !to || from === to) continue
    const path = document.createElementNS(svgNS, 'path')
    path.setAttribute('pathLength', '1')
    path.setAttribute('stroke-dasharray', '1')
    svg.prepend(path)
    paths.push({ from, to, path })
  }
  table.append(svg)
  // Follow the small lift on hover and the settling install, then sleep
  // until something moves. A clipped end never draws through the panels.
  const ms = pulse ? duration(500) : 240
  const until = performance.now() + ms + 60
  let frame = 0
  function fit() {
    const positions = new Map<HTMLElement, DOMRect>()
    for (const [tip, ring] of ends) {
      const r = visibleBox(tip)
      ring.style.display = r ? '' : 'none'
      if (!r) continue
      positions.set(tip, r)
      ring.setAttribute('cx', String(midX(r)))
      ring.setAttribute('cy', String(r.top + 2))
    }
    for (const { from, to, path } of paths) {
      const a = positions.get(from), b = positions.get(to)
      if (!a || !b) {
        path.removeAttribute('d')
        continue
      }
      const x = midX(a), y = a.top + 2, u = midX(b), v = b.top + 2
      const bend = Math.min(75, Math.abs(y - v) * .45 + Math.abs(x - u) * .18)
      const bendX = Math.abs(y - v) > Math.abs(x - u) ? (x > innerWidth / 2 ? -bend : bend) : 0
      const bendY = bendX ? 0 : (Math.min(y, v) < bend + 8 ? bend : -bend)
      path.setAttribute('d', `M${x} ${y} Q${(x + u) / 2 + bendX} ${(y + v) / 2 + bendY} ${u} ${v}`)
    }
    frame = !reduced && performance.now() < until ? requestAnimationFrame(fit) : 0
  }
  fit()
  if (!reduced) {
    for (const { path } of paths) path.animate([{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }],
      { duration: ms * .65, easing: 'ease-out' })
    for (const ring of ends.values()) ring.animate([{ r: '14px', opacity: 0 }, { r: '3px', opacity: 1 }],
      { duration: ms * .7, easing: 'ease-out' })
    if (pulse) svg.animate([{ opacity: 1 }, { opacity: 1, offset: .65 }, { opacity: 0 }], { duration: ms, fill: 'forwards' })
  }
  const update = () => { if (!frame) frame = requestAnimationFrame(fit) }
  window.addEventListener('scroll', update, true)
  window.addEventListener('resize', update)
  return () => {
    window.removeEventListener('scroll', update, true)
    window.removeEventListener('resize', update)
    cancelAnimationFrame(frame)
    svg.remove()
    table.querySelectorAll('[data-linked]').forEach(el => el.removeAttribute('data-linked'))
  }
}

export function useChoiceEcho({ links, v, timeline, drag }: BoardControls, root: RefObject<HTMLDivElement | null>) {
  const encounter = v.run?.phase === 'encounter-ice' ? v.run.ice : undefined
  const server = v.run && 'server:' + v.run.server
  const last = useRef({ links, timeline, encounter, server })
  useLayoutEffect(() => {
    const prev = last.current
    last.current = { links, timeline, encounter, server }
    const table = root.current
    if (!table || !links.links.length || drag) return
    const added = links.links.filter(link =>
      (server && server !== prev.server && link.to.key === server) ||
      (encounter && encounter !== prev.encounter && link.to.key === encounter) ||
      !prev.links.links.some(other => other.key === link.key))
    let stop: (() => void) | undefined
    const plate = added.length && table.querySelector<HTMLElement>('.choicePlate')
    if (plate && prev.timeline === timeline && !table.hasAttribute('data-seek')) {
      stop = afterBoardScroll(plate, () => {
        const remove = echo(table, added, true)
        const timer = setTimeout(remove, duration(500))
        return () => { clearTimeout(timer); remove() }
      })
    }
    let active: string | HTMLElement | undefined
    function highlight(end?: string | HTMLElement) {
      if (active === end) return
      stop?.()
      active = end
      // Hovering a shared tab follows its attachments' choices, never
      // the unrelated mark on the ice or program underneath it.
      const group = typeof end === 'string' ? links.groups.get(end)?.links :
        end?.dataset.hosting?.split(' ').flatMap(uid => links.groups.get(uid)?.links ?? [])
      stop = group?.length ? echo(table!, group, false) : undefined
    }
    const listeners = new AbortController()
    const opts = { signal: listeners.signal }
    table.addEventListener('pointerover', e => {
      if (e.pointerType === 'mouse' && !e.buttons) highlight(linkedEnd(e.target))
    }, opts)
    table.addEventListener('pointerout', e => {
      if (e.pointerType === 'mouse') highlight(e.buttons ? undefined : linkedEnd(e.relatedTarget))
    }, opts)
    table.addEventListener('focusin', e => {
      if (e.target instanceof Element && e.target.matches(':focus-visible')) highlight(linkedEnd(e.target))
    }, opts)
    table.addEventListener('focusout', () => highlight(), opts)
    table.addEventListener('pointerdown', () => highlight(), opts)
    return () => { listeners.abort(); stop?.() }
  }, [links, timeline, encounter, server, drag])
}
