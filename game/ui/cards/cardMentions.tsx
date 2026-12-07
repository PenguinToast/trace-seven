import { useLanguage } from '../i18n/language.tsx'
import type { Translate } from '../i18n/messages.ts'
import { Fragment } from 'react'
import { cards, type Card } from '../../catalog.ts'
import { displayKeywords } from '../table/keywordText.tsx'
import type { Term } from '../table/lessonTerms.ts'
import { nameKey, nameMatcher } from './names.ts'

// The caller supplies display text. Match only cards in this guide or puzzle.
export function cardMentions(ids: string[], pick: (id: string) => void, localize: (card: Card) => Card, t: Translate) {
  const prose = (part: string, seen?: Set<Term>) => displayKeywords(part, seen, t)
  if (!ids.length) return prose
  const byTitle = new Map(ids.map((id) => [nameKey(cards[id].title), cards[id]]))
  for (const id of ids) {
    const card = cards[id]
    byTitle.set(nameKey(localize(card).title), card)
  }
  const split = nameMatcher(byTitle)
  return (text: string) => {
    const seen = new Set<Term>()
    return split(text).map(({ text: part, ref: c }, i) => {
      return c ? <Mention key={i} c={c} pick={pick} /> : <Fragment key={i}>{prose(part, seen)}</Fragment>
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
