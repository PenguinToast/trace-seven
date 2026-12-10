import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef, type CSSProperties } from 'react'
import { Glyph } from '../icons.tsx'
import { BoardCard } from './BoardCard.tsx'
import { handEdges, reframeBoard } from './focus.ts'
import { observeLayout } from './observeLayout.ts'
import type { BoardControls } from './useTableControls.ts'

export function Hand({ controls }: { controls: BoardControls }) {
  const { t } = useLanguage()
  const { v } = controls
  const cards = v[v.side].hand
  const row = useRef<HTMLDivElement>(null)
  const fan = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const el = row.current!
    const spread = fan.current!
    const edges = () => {
      const { left, right } = handEdges(el, spread)
      el.toggleAttribute('data-more-left', left)
      el.toggleAttribute('data-more-right', right)
    }
    let width = el.clientWidth
    const stop = observeLayout(() => {
      // Safe area insets can change after the window's rotation event.
      if (width !== el.clientWidth && el.querySelector('[data-hand-choice]')) reframeBoard()
      width = el.clientWidth
      edges()
    }, el, spread)
    el.addEventListener('scroll', edges)
    return () => {
      stop()
      el.removeEventListener('scroll', edges)
    }
  }, [])

  function page(direction: number) {
    const el = row.current!
    el.scrollBy({ left: direction * el.clientWidth * .7, behavior: el.closest('.still') ? 'instant' : 'smooth' })
  }
  return (
    <div className="hand" ref={row} style={{ '--hand-count': cards.length } as CSSProperties}>
      <button className="bare handArrow" aria-label={t('Scroll hand left')} onClick={() => page(-1)}>
        <Glyph name="previous" />
      </button>
      <div ref={fan}>
        {cards.map((c, i) => <BoardCard key={c.uid} face={c} handIndex={i} controls={controls} owner={v.side} />)}
      </div>
      <button className="bare handArrow" aria-label={t('Scroll hand right')} onClick={() => page(1)}>
        <Glyph name="chevron" />
      </button>
    </div>
  )
}
