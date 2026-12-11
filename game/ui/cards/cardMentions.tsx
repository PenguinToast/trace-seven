import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { Fragment } from 'react'
import type { Message } from '../../engine/messages.ts'
import { cards, type Card } from '../../catalog.ts'
import { displayKeywords } from '../table/keywordText.tsx'
import type { Term } from '../table/lessonTerms.ts'
import { nameKey, nameMatcher } from './names.ts'

// The caller supplies display text. Match only cards in this guide or puzzle.
export function cardMentions(ids: string[], pick: (id: string) => void, language: Language, literal = false) {
  const prose = (part: string, seen?: Set<Term>) => displayKeywords(part, seen, language)
  if (!ids.length) return prose
  const byTitle = new Map(ids.map((id) => [nameKey(cards[id].title), cards[id]]))
  for (const id of ids) {
    const card = cards[id]
    byTitle.set(nameKey(language.card(card).title), card)
  }
  const split = nameMatcher(byTitle)
  return (text: string) => {
    const seen = new Set<Term>()
    return split(text).map(({ text: part, ref: c }, i) => {
      return c ? <Mention key={i} c={c} pick={pick} label={literal ? part : undefined} /> : <Fragment key={i}>{prose(part, seen)}</Fragment>
    })
  }
}

// Structured messages already carry exact card IDs. Do not look up their
// names in prose, where a translated title can also be an ordinary word.
export function messageMentions(message: Message, pick: (id: string) => void, language: Language) {
  const seen = new Set<Term>()
  return language.parts(message).map(({ id, text }, i) => id
    ? <Mention key={i} c={cards[id]} pick={pick} />
    : <Fragment key={i}>{displayKeywords(text, seen, language)}</Fragment>)
}

function Mention({ c, pick, label }: { c: Card; pick: (id: string) => void; label?: string }) {
  const { card, t } = useLanguage()
  const name = card(c).title
  return <button className="card-mention" aria-label={t('Inspect') + ' ' + name} aria-haspopup="dialog"
    data-preview={c.art} data-card-name={c.title} onClick={() => pick(c.id)}>
    {label ?? name}
  </button>
}
