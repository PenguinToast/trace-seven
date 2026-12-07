import { useLanguage } from '../i18n/language.tsx'
import { Fragment } from 'react'
import { cards, type Card } from '../../catalog.ts'
import { keywordText } from '../table/keywordText.tsx'
import type { Term } from '../table/lessonTerms.ts'
import { nameKey, nameMatcher } from './names.ts'

// Match full titles only among the cards in this guide or puzzle.
export function cardMentions(ids: string[], pick: (id: string) => void, localize?: (card: Card) => Card) {
  if (!ids.length) return keywordText
  const byTitle = new Map(ids.map((id) => [nameKey(cards[id].title), cards[id]]))
  if (localize) for (const id of ids) {
    const card = cards[id]
    byTitle.set(nameKey(localize(card).title), card)
  }
  const split = nameMatcher(byTitle)
  return (text: string) => {
    const seen = new Set<Term>()
    return split(text).map(({ text: part, ref: c }, i) => {
      return c ? <Mention key={i} c={c} pick={pick} /> : <Fragment key={i}>{keywordText(part, seen)}</Fragment>
    })
  }
}

function Mention({ c, pick }: { c: Card; pick: (id: string) => void }) {
  const { card, t } = useLanguage()
  const name = card(c).title
  return <button className="card-mention" aria-label={t('Inspect') + ' ' + name} aria-haspopup="dialog"
    data-preview={c.art} data-card-name={c.title} onClick={() => pick(c.id)}>
    {name}
  </button>
}
