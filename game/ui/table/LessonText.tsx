import { Fragment } from 'react'
import { richText } from '../richText.tsx'
import type { References } from './boardReferences.ts'
import { keywordText } from './keywordText.tsx'
import { glossaryEntry, type Term } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'

type Props = { children: string; references?: References; namesOnly?: boolean }

export function LessonText({ children, references, namesOnly }: Props) {
  if (!references) return keywordText(children)
  const seen = new Set<Term>()
  return children.split(references.pattern).map((part, i) => {
    const ref = references.find(part)
    if (!ref) return <Fragment key={i}>{namesOnly ? richText(part) : keywordText(part, seen)}</Fragment>
    const term = ref.server && (glossaryEntry(part) ?? glossaryEntry('Remote server'))
    if (term) {
      seen.add(term)
      return <Readout key={i} className="lessonTerm" data-card-name={part} aria-label={part} {...term}>{part}</Readout>
    }
    const where = [...new Set(ref.copies.map(c => c.location))].join(' · ')
    return <button key={i} className="boardRef" type="button" data-card-name={part}
      aria-label={'Locate ' + part} aria-description={where}>{part}</button>
  })
}
