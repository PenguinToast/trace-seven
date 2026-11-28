import { useLayoutEffect, useRef, type DragEvent, type SyntheticEvent } from 'react'
import type { board } from './board.ts'

// Only the card marker needs :has() to lift an overlapping card. Sharing
// it with servers would invalidate styles across the stacks on every hover.
function mark(targets: NodeListOf<HTMLElement>, visible: boolean) {
  for (const el of targets) el.toggleAttribute(el.dataset.uid ? 'data-aimed-card' : 'data-aimed', visible)
}

// Pointer, keyboard and drag previews only paint an outline. Keep them out
// of the decision state so crossing the mat doesn't re-render every card.
export function useActionPreview(menu: ReturnType<typeof board>, drag: string) {
  const active = useRef<{ source: HTMLElement; targets: NodeListOf<HTMLElement> } | undefined>(undefined)
  const clear = () => {
    if (!active.current) return
    mark(active.current.targets, false)
    active.current = undefined
  }
  const show = ({ currentTarget: source }: SyntheticEvent<HTMLElement>) => {
    if (active.current?.source === source) return
    clear()
    const { aimSite, aimCard } = source.dataset
    const selectors: string[] = []
    if (aimSite) {
      const id = CSS.escape(aimSite)
      selectors.push(`.site[data-site="${id}"], .commands [data-aim-site="${id}"]`)
    }
    if (aimCard) selectors.push(`.face[data-uid="${CSS.escape(aimCard)}"]`)
    const targets = source.closest('.table')!.querySelectorAll<HTMLElement>(selectors.join(','))
    mark(targets, true)
    active.current = { source, targets }
  }
  const leave = ({ currentTarget }: SyntheticEvent<HTMLElement>) => {
    if (active.current?.source === currentTarget) clear()
  }
  // The same DOM node may represent a different action on the next decision.
  useLayoutEffect(() => clear, [menu, drag])
  useLayoutEffect(() => {
    if (active.current && !active.current.source.isConnected) clear()
  })
  const link = (site?: string, card?: string) => site || card ? {
    'data-aim-site': site,
    'data-aim-card': card,
    onPointerEnter: show, onPointerLeave: leave,
    onFocus: show, onBlur: leave,
    onDragLeave: (e: DragEvent<HTMLElement>) => {
      if (!(e.relatedTarget instanceof Node) || !e.currentTarget.contains(e.relatedTarget)) leave(e)
    },
  } : undefined
  return { link, show }
}
