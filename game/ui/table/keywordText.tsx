import { catalogKey } from '../i18n/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { Fragment, memo } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import { linkedText, linkLabel, type ProsePart } from '../linkedText.tsx'
import { Readout } from './Readout.tsx'
import { definitionText, lessonTerms, subtypeEntry, glossaryEntry, type Term } from './lessonTerms.ts'

const Keyword = memo(function Keyword({ text, term, passive, translate, before, after }: {
  text: string; term?: Term; passive?: boolean; translate?: boolean; before?: string; after?: string
}) {
  const language = useLanguage()
  const { t, text: spoken } = language
  const label = translate ? t(catalogKey(text)) : text
  return term
    ? <Readout passive={passive} className="lessonTerm" aria-label={spoken(label)}
      label={term.label} help={<>{definitionText(term, language)}</>}>{linkLabel(richText(label), before, after)}</Readout>
    : richText(label)
})

type Parts = ReturnType<typeof lessonTerms>
function words(parts: Parts, passive?: boolean, strike?: Term) {
  return parts.map<ProsePart>(({ text, term }) => {
    if (!term) return richText(text)
    return (before, after) => {
      const word = <Keyword key={text} text={text} term={term} passive={passive} before={before} after={after} />
      return term === strike ? <s>{word}</s> : word
    }
  })
}

export function keywordParts(text: string, seen: Set<Term>, language: Language, source?: string) {
  return words(lessonTerms(text, seen, language, source))
}

// Already localized text needs glossary links without a second translation.
// Omit the translator for English printings with canonical emphasis offsets.
export function displayKeywords(text: string, seen?: Set<Term>, language?: Language, source?: string, passive = false, strike?: Term) {
  return linkedText(words(lessonTerms(text, seen, language, source), passive, strike), language?.locale)
}

function Keywords({ source, original, prior, passive, strike }: {
  source: string; original: Parts; prior?: Set<Term>; passive: boolean; strike?: Term
}) {
  const language = useLanguage()
  const { locale, t, names } = language
  const parts = locale === 'en' ? original : lessonTerms(names(t(catalogKey(source))), new Set(prior), language, source)
  return linkedText(words(parts, passive, strike), locale)
}

// A subroutine's info button reads the collected terms synchronously.
// Translate the entire sentence before looking for the displayed keywords.
export function keywordText(s: string, seen?: Set<Term>, passive = false, strike?: Term) {
  const prior = seen && new Set(seen)
  const original = lessonTerms(s, seen)
  return <Keywords source={s} original={original} prior={prior} passive={passive} strike={strike} />
}

export function statText(text: string, name: string) {
  return <Keyword text={text} term={glossaryEntry(name)} />
}

export function subtypeText(names: string[]) {
  return names.map((name, i) => <Fragment key={name}>
    {i ? ' • ' : ' / '}<Keyword text={name} term={subtypeEntry(name)} translate />
  </Fragment>)
}
