import { Fragment } from 'react'
import { cards } from '../../catalog.ts'
import { keywordText } from '../table/keywordText.tsx'
import type { Term } from '../table/lessonTerms.ts'
import { nameKey, namePattern } from './names.ts'

// Match full titles only among the cards in this guide or puzzle.
export function cardMentions(ids: string[], pick: (id: string) => void) {
  if (!ids.length) return keywordText
  const byTitle = new Map(ids.map((id) => [nameKey(cards[id].title), cards[id]]))
  const pattern = namePattern(byTitle.keys())
  return (text: string) => {
    const seen = new Set<Term>()
    return text.split(pattern).map((part, i) => {
      const c = byTitle.get(nameKey(part))
      return c ? (
        <button key={i} className="card-mention" aria-label={'Inspect ' + c.title} aria-haspopup="dialog"
          data-preview={c.art} data-card-name={c.title} onClick={() => pick(c.id)}>
          {c.title}
        </button>
      ) : <Fragment key={i}>{keywordText(part, seen)}</Fragment>
    })
  }
}
