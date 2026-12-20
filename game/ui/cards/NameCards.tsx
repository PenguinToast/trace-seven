import { memo, useMemo, useRef, useState, type Ref } from 'react'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import type { Action, Face, View } from '../../types.ts'
import type { NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { typeLabel } from './labels.ts'
import type { cardChoices } from '../table/board.ts'
import { priorityTitles } from '../table/naming.ts'
import { useFaceArt } from '../table/presentation.ts'
import { slots } from '../table/shortcuts.ts'
import { keyLabel, type TableShortcuts } from '../table/useTableShortcuts.ts'
import { ChoiceSource } from './ChoiceSource.tsx'
import { ChoiceTile } from './ChoiceTile.tsx'
import { nameMatch } from './nameMatches.ts'

type Items = NonNullable<ReturnType<typeof cardChoices>>['items']
const batch = 36
type Controls = { inspect: (face: Face) => void; choose: (a: Action) => void; disabled: NativeDisabled }

// Only newly revealed rows and changed bindings need updating as the
// catalogue grows. Language and artwork still follow the active providers.
const NameTile = memo(function NameTile({ item: { a, face }, inspect, choose, disabled, showType, binding, hint }: Controls & {
  item: Items[number]; showType: boolean; binding?: string; hint?: string
}) {
  const { title, t } = useLanguage()
  const art = useFaceArt()
  return <ChoiceTile row face={face} title={title(face)} art={art(face)}
    inspect={() => inspect(face)} button={{
      'data-action': a.key, disabled, 'aria-keyshortcuts': binding, 'data-keycap': hint,
      onClick: e => { if (e.detail <= 1) choose(a) },
    }}>
    {showType && <small>{typeLabel(cards[a.id!].type, t)}</small>}
  </ChoiceTile>
})

// Naming acts on a title, never a copy. Keep the public catalogue and its
// action keys intact, even when the effect refers to a particular pile.
export const NameCards = memo(function NameCards({ sheet, view, items, source, prompt, inspect, choose, close, shortcuts, disabled }: Controls & {
  sheet: Ref<HTMLDivElement>; view: View; items: Items; prompt: string; source?: Face
  close: () => void; shortcuts?: TableShortcuts
}) {
  const language = useLanguage()
  const { t, quantity } = language
  const list = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const [query, setQuery] = useState('')
  const [limit, show] = useState(batch)
  const needle = normalize(query)
  const priority = useMemo(() => priorityTitles(view), [view])
  const [known, other] = useMemo(() => {
    const known = { exact: [] as Items, partial: [] as Items }
    const other = { exact: [] as Items, partial: [] as Items }
    for (const item of items) {
      const id = item.a.id!
      const match = nameMatch(cards[id], needle, language)
      if (match) (priority.has(id) ? known : other)[match].push(item)
    }
    return [known.exact.concat(known.partial), other.exact.concat(other.partial)]
  }, [items, needle, priority, language])
  const count = known.length + other.length
  function filter(q: string) {
    list.current!.scrollTop = 0
    show(batch)
    setQuery(q)
  }
  const more = () => show(limit + batch)
  function tile(item: Items[number], index: number) {
    const binding = shortcuts?.binding(slots[index])
    return <NameTile key={item.a.key} item={item} showType={view.naming !== 'agenda'}
      inspect={inspect} choose={choose} disabled={disabled}
      binding={binding} hint={binding && shortcuts?.hints ? keyLabel(binding) : undefined} />
  }
  return <div className="pickSheet nameSheet" ref={sheet}>
    <div className="pickSummary">
      {source?.id && <div className="pickSources"><ChoiceSource face={source} showPile={false} inspect={() => inspect(source)} /></div>}
      <h2>{prompt}<small aria-live="polite"><span aria-hidden="true">{count}</span>
        <span className="srOnly">{quantity(count, 'card')}</span></small></h2>
      <input ref={input} type="search" aria-label={t('Search cards')} placeholder={t('Find a name or type')}
        value={query} onChange={e => filter(e.target.value)} onKeyDown={e => {
          if (e.key === 'Escape' && query && !e.nativeEvent.isComposing) {
            e.preventDefault()
            filter('')
          }
        }} />
    </div>
    <div ref={list} className="pickList searchable"
      data-columns={count <= 2 ? Math.max(known.length, other.length) : undefined}
      onScroll={limit < count ? e => {
        const el = e.currentTarget
        if (el.scrollHeight - el.scrollTop < 2 * el.clientHeight) more()
      } : undefined}
      onFocus={limit < count ? e => {
        // Tab and grid arrows should continue past the last rendered row.
        if (e.target.closest('.pickTile:nth-last-child(-n+6)')) more()
      } : undefined}>
      {!!known.length && <h3>{t(view.naming === 'heap' ? 'Heap' : view.naming === 'archives' ? 'Archives' : 'Known cards')}</h3>}
      {known.slice(0, limit).map(tile)}
      {!!known.length && !!other.length && limit > known.length && <h3>{t('Other cards')}</h3>}
      {limit > known.length && other.slice(0, limit - known.length).map((item, i) => tile(item, known.length + i))}
      {!count && <button className="bare" onClick={() => { filter(''); input.current?.focus() }}>{t('No matches · Clear filter')}</button>}
    </div>
    <div className="pickFooter"><button className="bare" onClick={close}>{t('View board')}</button></div>
  </div>
})
