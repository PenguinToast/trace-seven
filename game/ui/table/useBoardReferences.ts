import { useLayoutEffect, useMemo, type RefObject } from 'react'
import type { View } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { boardReferences, type References } from './boardReferences.ts'
import { peekBoard } from './focus.ts'
import './references.css'

function targets(table: HTMLElement, refs: References, anchor: HTMLElement) {
  const { cardRef, cardName } = anchor.dataset
  const ref = cardRef ? refs.target(cardRef) : refs.find(cardName!)
  const find = (selector: string) => table.querySelector<HTMLElement>(selector)
  if (!ref) return []
  if (ref.server) return [find('[data-site="' + CSS.escape(ref.server) + '"]')]
  return ref.copies.map(({ uid, score }) => {
    const id = '[data-uid="' + CSS.escape(uid) + '"]'
    const card = find('[data-opponent-uid="' + CSS.escape(uid) + '"]') ?? find(':is(.arena, .pilot, .openHand) ' + id)
    if (card?.closest('.openHand') && !card.offsetWidth) return find('.peekHand')
    return card ?? (score ? find('.pilot.' + score + ' .track') : find('.accessCard' + id)) ??
      find('.task[data-ice="' + CSS.escape(uid) + '"] :is(.inlineIce, .iceStats)')
  })
}

// This is a visual preview only. Never focus or click the board control,
// or use the selection/drag state to lift a referenced card.
export function useBoardReferences(desk: RefObject<HTMLElement | null>, view: View, selected?: string, openHands?: boolean) {
  const { translate, title, locale } = useLanguage()
  const refs = useMemo(() => boardReferences(view, selected, openHands, { translate, title, locale }), [view, selected, openHands, translate, title, locale])
  useLayoutEffect(() => {
    const panel = desk.current
    const table = panel?.closest<HTMLElement>('.table')
    if (!panel || !table) return
    let active: HTMLElement | undefined
    let dismissOnTap: HTMLElement | undefined
    let lit: HTMLElement[] = []
    let restore: (() => void) | undefined
    let delay: number | undefined
    const source = (node: EventTarget | null) => node instanceof Element && !node.closest('dialog')
      ? node.closest<HTMLElement>('[data-card-name], [data-card-ref]') : null

    function clear(returnToMove = true) {
      clearTimeout(delay)
      active?.removeAttribute('data-locating')
      for (const el of lit) el.removeAttribute('data-located')
      lit = []
      active = undefined
      if (returnToMove) restore?.()
      restore = undefined
    }
    const show = (anchor: HTMLElement, hover = false) => {
      if (active === anchor) return
      clear()
      active = anchor
      const locate = () => {
        lit = targets(table, refs, anchor).filter(el => el !== null)
        if (!lit.length) return
        anchor.setAttribute('data-locating', '')
        for (const el of lit) el.setAttribute('data-located', '')
        const first = lit[0]
        if (first.closest('.arena')) restore = peekBoard(first.querySelector<HTMLElement>('.sitename') ?? first)
      }
      if (hover) delay = window.setTimeout(locate, 140)
      else locate()
    }

    const controller = new AbortController()
    const { signal } = controller
    panel.addEventListener('pointermove', e => {
      if (e.pointerType !== 'mouse' || e.buttons) return
      const button = source(e.target)
      if (button) show(button, true)
    }, { signal })
    panel.addEventListener('pointerout', e => {
      if (e.pointerType === 'mouse' && active && source(e.target) === active &&
          source(e.relatedTarget) !== active && !active.matches(':focus-visible')) clear()
    }, { signal })
    panel.addEventListener('focusin', e => {
      const button = source(e.target)
      if (button?.matches(':focus-visible')) show(button)
    }, { signal })
    panel.addEventListener('focusout', e => {
      if (active && e.target === active) clear()
    }, { signal })
    panel.addEventListener('click', e => {
      const button = source(e.target)
      if (!button) return
      if (button === dismissOnTap && e.detail) clear()
      else show(button)
      dismissOnTap = undefined
    }, { signal })
    window.addEventListener('keydown', e => {
      if (!active || e.key !== 'Escape') return
      clear()
      // Leave native popover dismissal intact, without cancelling a move.
      e.stopPropagation()
    }, { capture: true, signal })
    window.addEventListener('pointerdown', e => {
      // WebKit can deliver a mouse click after a touch. Remember whether
      // this tap started on the active link before focus events change it.
      dismissOnTap = e.pointerType === 'touch' && source(e.target) === active ? active : undefined
      if (active && source(e.target) !== active)
        clear(e.target instanceof Element && !!e.target.closest('.desk'))
    }, { capture: true, signal })
    window.addEventListener('wheel', () => clear(false), { passive: true, signal })
    return () => {
      clear(false)
      controller.abort()
    }
  }, [desk, refs])
  return refs
}
