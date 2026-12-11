import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { linkedText, linkLabel, type ProsePart } from '../linkedText.tsx'
import type { Message } from '../../engine/messages.ts'
import { cards, type Card } from '../../catalog.ts'
import { displayKeywords, keywordParts } from '../table/keywordText.tsx'
import type { Term } from '../table/lessonTerms.ts'
import { nameKey, nameMatcher } from './names.ts'

// The caller supplies display text. Match only cards in this guide or puzzle.
export function cardMentions(ids: string[], pick: (id: string) => void, language: Language, literal = false) {
  if (!ids.length) return (part: string) => displayKeywords(part, undefined, language)
  const byTitle = new Map(ids.map((id) => [nameKey(cards[id].title), cards[id]]))
  for (const id of ids) {
    const card = cards[id]
    byTitle.set(nameKey(language.card(card).title), card)
  }
  const split = nameMatcher(byTitle)
  return (text: string) => {
    const seen = new Set<Term>()
    return linkedText(split(text).flatMap<ProsePart>(({ text: part, ref: c }) =>
      c ? mention(c, pick, literal ? part : undefined) : keywordParts(part, seen, language)), language.locale)
  }
}

// Structured messages already carry exact card IDs. Do not look up their
// names in prose, where a translated title can also be an ordinary word.
export function messageMentions(message: Message, pick: (id: string) => void, language: Language) {
  const seen = new Set<Term>()
  return linkedText(language.parts(message).flatMap<ProsePart>(({ id, text }) => id
    ? mention(cards[id], pick)
    : keywordParts(text, seen, language)), language.locale)
}

function mention(c: Card, pick: (id: string) => void, label?: string): ProsePart {
  return (before, after) => <Mention c={c} pick={pick} label={label} before={before} after={after} />
}

function Mention({ c, pick, label, before, after }: {
  c: Card; pick: (id: string) => void; label?: string; before: string; after: string
}) {
  const { card, t } = useLanguage()
  const name = card(c).title
  return <button className="card-mention" aria-label={t('Inspect') + ' ' + name} aria-haspopup="dialog"
    data-preview={c.art} data-card-name={c.title} onClick={() => pick(c.id)}>
    {linkLabel(label ?? name, before, after)}
  </button>
}
