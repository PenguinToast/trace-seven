import { canonicalSpelling } from '../cards/names.ts'
import type { LocalizedTitle } from '../i18n/slots.ts'
import { visibleLimit } from '../disabled.ts'
import { useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import type { Side } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Icon } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { Modal } from '../shared.tsx'
import { SetupHelp } from './SetupHelp.tsx'
import './history.css'

type Source = { copy: string; id: string; title: LocalizedTitle; location: string }
export type HistoryItem = {
  key: string
  source?: Source
  label?: string
  detail?: string
  help?: string[]
  count?: number
  once?: boolean
  set: (n: number) => void
}

function CardHeading({ source }: { source: Source }) {
  const art = useCardArt()(cards[source.id].art)
  return <span className="ps-historySource">
    <img src={art} alt="" data-preview={art} loading="lazy" />
    <span><b>{source.title}</b><small>{source.location}</small></span>
  </span>
}

function HistoryList({ items, choose, query }: {
  items: HistoryItem[]; choose?: (item: HistoryItem) => void; query?: string
}) {
  const { t, text } = useLanguage()
  const name = (i: HistoryItem) =>
    [i.source?.title, i.source?.location, i.label && text(i.label), i.detail].filter(Boolean).join(' · ')
  const words = normalize(query ?? '').split(' ').filter(Boolean)
  const groups = new Map<string, HistoryItem[]>()
  const basic: HistoryItem[] = []
  for (const i of items) {
    if (words.length) {
      const match = normalize([name(i), i.source && canonicalSpelling(cards[i.source.id]), ...(i.help?.map(text) ?? [])].join(' '))
      if (!words.every(word => match.includes(word))) continue
    }
    if (!i.source) basic.push(i)
    else {
      const group = groups.get(i.source.copy) ?? []
      group.push(i)
      groups.set(i.source.copy, group)
    }
  }

  function row(i: HistoryItem) {
    const title = name(i)
    const caption = !i.label && i.source ? <CardHeading source={i.source} />
      : <span className="ps-historyEffect">{richText(i.label ?? '')}{i.detail && <small>{i.detail}</small>}</span>
    return <div key={i.key} className="ps-historyRow">
      {choose
        ? <button className="ps-historyPick" aria-label={title} data-history-key={i.key} onClick={() => choose(i)}>
            <Icon name="plus" />{caption}
          </button>
        : caption}
      {i.help && <SetupHelp label={text(i.label ?? title)} heading={richText(i.label ?? title)}
        help={i.help.map((line, n) => <span className="ps-historyDetail" key={n}>{richText(line)}</span>)} />}
      {!choose && <>
        {!i.once && <input type="number" aria-label={title} min={1} max={99} value={i.count}
          onFocus={e => e.target.select()} onChange={e => {
            const n = e.target.valueAsNumber
            if (Number.isInteger(n) && n > 0 && n <= 99) i.set(n)
          }} />}
        <button className="ps-historyRemove" aria-label={t('Remove') + ' · ' + title}
          onClick={() => i.set(0)}><Icon name="delete" /></button>
      </>}
    </div>
  }
  return <>
    {[...groups].map(([copy, group]) => <div className="ps-historyCard" key={copy}>
      {group[0].label && <CardHeading source={group[0].source!} />}
      {group.map(row)}
    </div>)}
    {basic.length > 0 && <div className="ps-historyBasic">{basic.map(row)}</div>}
    {query && !basic.length && !groups.size && <p role="status">{t('No matches. Try a shorter term.')}</p>}
  </>
}

export function HistoryFacts({ name, items, side }: { name: string; items: HistoryItem[]; side: Side }) {
  const { t } = useLanguage()
  const [query, search] = useState<string>()
  if (!items.length) return null
  const options = items.filter(item => !item.count)
  const selected = items.filter(item => item.count)
  const close = () => search(undefined)
  return <section className="ps-historyGroup" aria-label={name}>
    <div className="ps-historyBar">
      <b>{name}</b>
      <button type="button" aria-haspopup="dialog" aria-label={t('Add') + ' · ' + name}
        disabled={visibleLimit(!options.length, 'count')} onClick={() => search('')}><Icon name="plus" />{t('Add')}</button>
    </div>
    <HistoryList items={selected} />
    {query !== undefined && createPortal(
      <Modal label={name} close={close}>
        <section className={'pSettings ps-historyPicker ps-' + side}>
          <h2>{name}</h2>
          <div className="ps-historySearch">
            <Icon name="search" />
            <input type="search" aria-label={t('Search')} placeholder={t('Search')} value={query}
              onChange={e => search(e.target.value)} />
          </div>
          <div className="ps-historyResults" key={query}>
            <HistoryList items={options} query={query} choose={item => { item.set(1); close() }} />
          </div>
        </section>
      </Modal>, document.body)}
  </section>
}
