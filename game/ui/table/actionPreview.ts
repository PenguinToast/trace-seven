import { useLayoutEffect, useMemo, useRef, type SyntheticEvent } from 'react'
import type { board } from './board.ts'
import { installHostUid } from '../../engine/installLocation.ts'
import { installedSelector, midX, visibleBox } from './motionElements.ts'

// Only the card marker needs :has() to lift an overlapping card. Sharing
// it with servers would invalidate styles across the stacks on every hover.
function mark(targets: NodeListOf<HTMLElement>, visible: boolean) {
  for (const el of targets) el.toggleAttribute(el.dataset.uid ? 'data-aimed-card' : 'data-aimed', visible)
}

// Aim at the tab edge without crossing the text of either the card
// or the server. Discard screen coordinates if the mat moves.
function aimRun(table: Element) {
  const path = table.querySelector<SVGPathElement>('.relayAim path')
  if (!path || !table.querySelector('[data-run-target][data-aimed]')) return
  const from = visibleBox(table.querySelector('.relayArt'))
  const to = visibleBox(table.querySelector('.site[data-aimed] .siteVerb'))
  if (!from || !to || from.top <= to.bottom) return
  const { left, top } = path.ownerSVGElement!.getBoundingClientRect()
  const x1 = midX(from) - left, x2 = midX(to) - left
  const y1 = from.top - top, y2 = to.bottom - top, y = (y1 + y2) / 2
  path.setAttribute('d', `M${x1} ${y1}C${x1} ${y},${x2} ${y},${x2} ${y2}`)
  const events = new AbortController()
  const clear = () => { events.abort(); path.removeAttribute('d') }
  for (const name of ['scroll', 'resize'])
    window.addEventListener(name, clear, { signal: events.signal, capture: true })
  return clear
}

// Pointer, keyboard and drag previews only paint an outline. Keep them out
// of the decision state so crossing the mat doesn't re-render every card.
export function useActionPreview(menu: ReturnType<typeof board>, drag: string) {
  const active = useRef<{ source: HTMLElement; targets: NodeListOf<HTMLElement>; stop?: () => void } | undefined>(undefined)
  const clear = () => {
    if (!active.current) return
    mark(active.current.targets, false)
    active.current.stop?.()
    active.current = undefined
  }
  const show = ({ currentTarget: source }: { currentTarget: HTMLElement }) => {
    if (active.current?.source === source) return
    clear()
    const { aimSite, aimCard } = source.dataset
    const selectors: string[] = []
    if (aimSite) {
      const id = CSS.escape(aimSite)
      selectors.push(`.site[data-site="${id}"], .commands [data-aim-site="${id}"], [data-run-target="${id}"]`)
    }
    if (aimCard) selectors.push(installedSelector(aimCard))
    if (!selectors.length) return
    const table = source.closest('.table')!
    const targets = table.querySelectorAll<HTMLElement>(selectors.join(','))
    mark(targets, true)
    active.current = { source, targets, stop: aimSite ? aimRun(table) : undefined }
  }
  const leave = ({ currentTarget }: SyntheticEvent<HTMLElement>) => {
    if (active.current?.source === currentTarget) clear()
  }
  // The same DOM node may represent a different action on the next decision.
  useLayoutEffect(() => clear, [menu, drag])
  useLayoutEffect(() => {
    if (active.current && !active.current.source.isConnected) clear()
  })
  const link = (site?: string, card?: string) => {
    if (!site && !card) return
    const host = installHostUid(site)
    return {
      'data-aim-site': host ? undefined : site,
      'data-aim-card': host ?? card,
      onPointerEnter: show, onPointerLeave: leave,
      onFocus: show, onBlur: leave,
    }
  }
  // All three handlers close over only the active DOM marker.
  return useMemo(() => ({ link, show, clear }), [])
}
