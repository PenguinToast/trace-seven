import { canonicalSpelling } from './names.ts'
import type { LocalizedTitle } from '../i18n/slots.ts'
import { useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react'
import { animationGoals } from '../../achievements.ts'
import { animatedCards, cardAnimations, type AnimatedCard, type CardAnimations } from '../../cardAnimations.ts'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Modal, dismissMenu } from '../shared.tsx'
import { useCardArt } from './artwork.ts'

const filters = { all: 'All', runner: 'Runner', corp: 'Corp', unlocked: 'Unlocked' } as const
type Filter = keyof typeof filters
const compact = animatedCards.length <= 6

export function AnimationCards({ id, pick, current, rewards }: {
  id: AnimatedCard; pick: (card: AnimatedCard) => void; current: CardAnimations; rewards: string[]
}) {
  const { t, card, locale } = useLanguage()
  const art = useCardArt()
  const group = useId()
  const [open, show] = useState(false)
  const [search, find] = useState('')
  const [filter, narrow] = useState<Filter>('all')
  const field = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const entries = useMemo(() => {
    const owned = new Set(rewards)
    const options = animatedCards.map(k => {
      const title = card(cards[k]).title
      return {
        k, title, side: cards[k].side, text: normalize(title + ' ' + canonicalSpelling(cards[k])),
        earned: cardAnimations[k].filter(name => owned.has(animationGoals[name].id)).length,
      }
    })
    const compare = new Intl.Collator(locale, { numeric: true }).compare
    return options.sort((a, b) => compare(a.title, b.title))
  }, [card, locale, rewards])
  // Return to the current card on reopening. New searches start at the top.
  useLayoutEffect(() => {
    list.current?.scrollTo(0, 0)
  }, [search, filter])
  useLayoutEffect(() => {
    if (open) list.current?.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'center' })
  }, [open])
  const caption = (k: AnimatedCard) => t(current[k] ?? 'Standard reveal')
  function select(k: AnimatedCard, control: HTMLElement) {
    pick(k)
    dismissMenu(control, () => show(false))
  }
  function summary(k: AnimatedCard, title: LocalizedTitle) {
    return <>
      <span className="animationThumb"><img loading="lazy" src={art(cards[k].art)} alt="" /></span>
      <span className="animationTitle">{title}<small>{caption(k)}</small></span>
    </>
  }
  function tile({ k, title, side, earned }: typeof entries[number]) {
    const count = earned + '/' + cardAnimations[k].length
    return <button key={k} className={side} aria-pressed={id === k} aria-label={title}
      aria-description={[t(filters[side]), caption(k), t('Unlocked') + ' ' + count].join(' · ')}
      onClick={e => select(k, e.currentTarget)}>
      {summary(k, title)}
      <span className="animationCount" data-earned={!!earned}><Glyph name="trophy" />{count}</span>
    </button>
  }

  const index = entries.findIndex(e => e.k === id)
  const needle = normalize(search)
  const inFilter = (e: typeof entries[number]) =>
    filter === 'all' || e.side === filter || (filter === 'unlocked' && e.earned > 0)
  const visible = open ? entries.filter(e => e.text.includes(needle) && inFilter(e)) : []
  function step(offset: number) {
    const next = entries[(index + entries.length + offset) % entries.length]
    // The arrows move through the full catalog. Reopening the picker
    // should still show that card after stepping outside a search.
    if (!next.text.includes(needle)) find('')
    if (!inFilter(next)) narrow('all')
    pick(next.k)
  }
  return <>
    <div className="animationSwitch" data-compact={entries.length < 10 || undefined}>
      <button aria-label={t('Previous card')} onClick={() => step(-1)}><Glyph name="previous" /></button>
      <button aria-label={t('Choose a card')} aria-describedby={group} aria-haspopup="dialog" aria-expanded={open}
        onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
        <span className="animationCurrent" id={group} aria-live="polite">
          {summary(id, entries[index].title)}<small>{index + 1}/{entries.length}</small>
        </span>
        <Glyph name="chevron" />
      </button>
      <button aria-label={t('Next card')} onClick={() => step(1)}><Glyph name="chevron" /></button>
    </div>
    {open && <Modal menu label={t('Choose a card')} close={() => show(false)}>
      <section className="animationLibrary" data-compact={compact || undefined}
        style={{ '--cards': entries.length, '--pairs': Math.ceil(entries.length / 2) } as CSSProperties}>
        <h2>{t('Choose a card')} {!compact && <small role="status">{visible.length}/{entries.length}</small>}</h2>
        {!compact && <>
          <input type="search" ref={field} aria-label={t('Search cards')} placeholder={t('Search cards')} value={search}
            onChange={e => find(e.target.value)}
            onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Enter' && visible.length === 1) { e.preventDefault(); select(visible[0].k, e.currentTarget) }
              if (e.key === 'ArrowDown') { e.preventDefault(); list.current?.querySelector('button')?.focus() }
            }} />
          <div className="animationFilters" role="group" aria-label={t('Card animations')}>
            {(Object.keys(filters) as Filter[]).map(key =>
              <button key={key} aria-pressed={key === filter} onClick={() => narrow(key)}>{t(filters[key])}</button>)}
          </div>
        </>}
        <div ref={list} className="animationCards" role="group" aria-label={t('Card')}>
          {visible.map(tile)}
          {!visible.length && <div><p>{t('No matching cards')}</p>
            <button onClick={() => { narrow('all'); find(''); field.current?.focus() }}>{t('Clear search and filters')}</button></div>}
        </div>
      </section>
    </Modal>}
  </>
}
