import { cardLabel } from '../cards/names.ts'
import { useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react'
import { cards, type Card } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { Icon } from '../icons.tsx'
import { searchCards } from '../workshop/search.ts'
import './cardPicker.css'

type Props = {
  title: string
  value: string
  onChoose: (id: string) => void
  onBack: () => void
  anyLabel?: string
  prioritized: ReadonlySet<string>
  filter?: (c: Card) => boolean
}

export function useCatalog() {
  const language = useLanguage()
  return useMemo(() => {
    const compare = new Intl.Collator(language.locale).compare
    return Object.values(cards).sort((a, b) => compare(language.card(a).title, language.card(b).title))
  }, [language])
}

export function CardTile({
  card,
  selected,
  onClick,
  add,
}: {
  card: Card
  selected?: boolean
  onClick: () => void
  add?: boolean
}) {
  const language = useLanguage()
  const art = useCardArt()(card.art)
  const name = cardLabel(language.card(card).title)
  return (
    <button
      type="button"
      className="cp-tile"
      data-preview={art}
      aria-label={language.t(add ? 'Add {card}' : 'Choose {card}', { card: name })}
      aria-pressed={selected}
      onClick={onClick}
    >
      <img alt="" src={art} loading="lazy" decoding="async" draggable={false} />
      <span>{name}</span>
      {selected && (
        <i>
          <Icon name="check" />
        </i>
      )}
    </button>
  )
}

export function CardSearch({
  query,
  change,
  results,
  field,
}: {
  query: string
  change: (text: string) => void
  results: RefObject<HTMLDivElement | null>
  field?: RefObject<HTMLInputElement | null>
}) {
  const local = useRef<HTMLInputElement>(null)
  const input = field ?? local
  const { t } = useLanguage()
  function update(text: string) {
    change(text)
    if (results.current) results.current.scrollTop = 0
  }
  return (
    <div className="cp-search">
      <Icon name="search" />
      <input
        ref={input}
        type="search"
        aria-label={t('Find cards')}
        placeholder={t('Name, type or faction')}
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        value={query}
        onChange={e => update(e.target.value)}
        onKeyDown={e => {
          if (e.nativeEvent.isComposing || !['Enter', 'ArrowDown'].includes(e.key)) return
          e.preventDefault()
          const hits = results.current?.querySelectorAll<HTMLButtonElement>('button[data-preview]')
          if (e.key === 'Enter' && query.trim() && hits?.length === 1) hits[0].click()
          else hits?.[0]?.focus()
        }}
      />
      {query && (
        <button
          type="button"
          aria-label={t('Clear search')}
          onClick={() => {
            update('')
            input.current?.focus()
          }}
        >
          <Icon name="close" />
        </button>
      )}
    </div>
  )
}

export function CardPicker({ title, value, onChoose, onBack, anyLabel, prioritized, filter }: Props) {
  const language = useLanguage()
  const { t, quantity } = language
  const catalog = useCatalog()
  const [query, search] = useState('')
  const root = useRef<HTMLElement>(null)
  const field = useRef<HTMLInputElement>(null)
  const back = useRef<HTMLButtonElement>(null)
  const results = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const dialog = root.current?.closest('dialog')
    if (dialog) dialog.scrollTop = 0
    const focus = matchMedia('(pointer: fine)').matches ? field : back
    focus.current?.focus({ preventScroll: true })
  }, [])
  // The chooser occupies the parent dialog. Escape returns to its originating field.
  useLayoutEffect(() => {
    const dialog = root.current?.closest('dialog')
    const cancel = (e: Event) => {
      if (e.target !== dialog) return
      e.preventDefault()
      e.stopImmediatePropagation()
      onBack()
    }
    dialog?.addEventListener('cancel', cancel, true)
    return () => dialog?.removeEventListener('cancel', cancel, true)
  }, [onBack])
  const matching = searchCards(query, filter ? catalog.filter(filter) : catalog, language)
  const here = matching.filter(c => prioritized.has(c.id))
  const elsewhere = matching.filter(c => !prioritized.has(c.id))
  function section(name: string, choices: Card[]) {
    if (!choices.length) return null
    return (
      <div className="cp-section" role="group" aria-label={name}>
        <div className="cp-sectionLabel">
          {name} <span>{choices.length}</span>
        </div>
        <div className="cp-grid">
          {choices.map(c => (
            <CardTile key={c.id} card={c} selected={value === c.id} onClick={() => onChoose(c.id)} />
          ))}
        </div>
      </div>
    )
  }
  return (
    <section
      ref={root}
      className="cardPicker"
      aria-label={title}
      onKeyDown={e => {
        if (!e.nativeEvent.isComposing && e.key === 'Escape') {
          e.preventDefault()
          e.stopPropagation()
          onBack()
        }
      }}
    >
      <div className="cp-bar">
        <button ref={back} type="button" onClick={onBack} aria-label={t('Back')}>
          <Icon name="back" />
        </button>
        <h2>{title}</h2>
      </div>
      <CardSearch field={field} query={query} change={search} results={results} />
      <div className="cp-results" ref={results}>
        {anyLabel && !query.trim() && (
          <button className="cp-any" type="button" aria-pressed={!value} onClick={() => onChoose('')}>
            <Icon name="deck" />
            <span>{anyLabel}</span>
            {!value && <Icon name="check" />}
          </button>
        )}
        <span className="cp-live" aria-live="polite">
          {quantity(matching.length, 'card')}
        </span>
        {section(t('Starting position'), here)}
        {section(t(here.length ? 'Other cards' : query ? 'Results' : 'Available cards'), elsewhere)}
        {!matching.length && (
          <div className="cp-empty">
            <Icon name="search" />
            <strong>{t('No matching cards')}</strong>
          </div>
        )}
      </div>
    </section>
  )
}
