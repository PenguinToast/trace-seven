import type { Translate } from '../i18n/messages.ts'
import { Fragment, memo } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import { text as spoken } from '../symbols.ts'
import { Readout } from './Readout.tsx'
import { lessonTerms, subtypeEntry, glossaryEntry, type Term } from './lessonTerms.ts'

const Keyword = memo(function Keyword({ text, term, passive, translate }: { text: string; term?: Term; passive?: boolean; translate?: boolean }) {
  const { t } = useLanguage()
  const label = translate ? t(text) : text
  return term
    ? <Readout passive={passive} className="lessonTerm" aria-label={spoken(label)} {...term}>{richText(label)}</Readout>
    : richText(label)
})

type Parts = ReturnType<typeof lessonTerms>
function words(parts: Parts, passive?: boolean, strike?: Term) {
  return parts.map(({ text, term }, i) => {
    const word = <Keyword key={i + text} text={text} term={term} passive={passive} />
    return strike && term === strike ? <s key={i + text}>{word}</s> : word
  })
}

// Already localized text needs glossary links without a second translation.
// Omit the translator for English printings with canonical emphasis offsets.
export function displayKeywords(text: string, seen?: Set<Term>, t?: Translate) {
  return words(lessonTerms(text, seen, t))
}

function Keywords({ source, original, prior, passive, strike }: {
  source: string; original: Parts; prior?: Set<Term>; passive: boolean; strike?: Term
}) {
  const { locale, t } = useLanguage()
  const parts = locale === 'en' ? original : lessonTerms(t(source), new Set(prior), t)
  return words(parts, passive, strike)
}

// A subroutine's info button reads the collected terms synchronously.
// Translate the entire sentence before looking for the displayed keywords.
export function keywordText(s: string, seen?: Set<Term>, passive = false, strike?: Term) {
  const prior = seen && new Set(seen)
  const original = lessonTerms(s, seen)
  return <Keywords source={s} original={original} prior={prior} passive={passive} strike={strike} />
}

export function statText(text: string, name: string) {
  return <Keyword text={text} term={glossaryEntry(name)} translate />
}

export function subtypeText(names: string[]) {
  return names.map((name, i) => <Fragment key={name}>
    {i ? ' • ' : ' / '}<Keyword text={name} term={subtypeEntry(name)} translate />
  </Fragment>)
}
