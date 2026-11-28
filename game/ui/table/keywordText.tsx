import { Fragment, memo } from 'react'
import { richText } from '../richText.tsx'
import { text as spoken } from '../symbols.ts'
import { Readout } from './Readout.tsx'
import { lessonTerms, subtypeEntry, glossaryEntry, type Term } from './lessonTerms.ts'

const Keyword = memo(function Keyword({ text, term, passive }: { text: string; term?: Term; passive?: boolean }) {
  return term
    ? <Readout passive={passive} className="lessonTerm" aria-label={spoken(text)} {...term}>{richText(text)}</Readout>
    : richText(text)
})

// In a selectable row, a passive span can show help without nesting
// buttons or taking over the row’s ordinary action.
export function keywordText(s: string, seen?: Set<Term>, passive = false) {
  return lessonTerms(s, seen).map(({ text, term }, i) =>
    <Keyword key={i + text} text={text} term={term} passive={passive} />)
}

export function statText(text: string, name: string) {
  return <Keyword text={text} term={glossaryEntry(name)} />
}

export function subtypeText(names: string[]) {
  return names.map((name, i) => <Fragment key={name}>
    {i ? ' • ' : ' / '}<Keyword text={name} term={subtypeEntry(name)} />
  </Fragment>)
}
