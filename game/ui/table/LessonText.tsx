import { serverName } from '../../engine/messages.ts'
import type { MessagePart } from '../i18n/log.ts'
import type { MessageValues } from '../i18n/messages.ts'
import { Fragment, memo } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { identityName, title as printedTitle } from '../cards/names.ts'
import { Glyph, type IconName } from '../icons.tsx'
import { richText } from '../richText.tsx'
import type { References } from './boardReferences.ts'
import { displayKeywords } from './keywordText.tsx'
import { glossaryEntry, type Term } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'

type Props = { references?: References; namesOnly?: boolean }
const icons = /(\{(?:launch|info|click|diamond|replay|chevrons|check|pause)\})/

// Translated instructions retain canonical card names. Split the sentence
// after translation so languages can put the links in a different order.
// Only the current view can provide a target for a board highlight.
export const LessonText = memo(function LessonText({ children, values, ...props }: Props & { children: string; values?: MessageValues }) {
  const { t } = useLanguage()
  return <LessonContent {...props} localizeNames source={children}>{t(children, values)}</LessonContent>
})

// Only free-form lessons need to recover links by spelling. For structured
// captions, follow each public reference through the current seat’s view.
export const LessonContent = memo(function LessonContent({ children: text, references, namesOnly, localizeNames, source }: Props & { children: string | MessagePart[]; localizeNames?: boolean; source?: string }) {
  const language = useLanguage()
  const { title, t, names } = language
  const seen = new Set<Term>()
  const render = (part: string) => part.split(icons).map((chunk, i) =>
    <Fragment key={i}>{i % 2 ? <Glyph name={chunk.slice(1, -1) as IconName} />
      : namesOnly ? richText(chunk) : displayKeywords(chunk, seen, language, source)}</Fragment>)
  const parts = typeof text === 'string'
    ? references?.split(text) ?? [{ text }]
    : text.map(part => ({ text: part.text, ref: references?.resolve(part) }))
  return parts.map(({ text: part, ref }, i) => {
    if (!ref) return <Fragment key={i}>{render(localizeNames ? names(part) : part)}</Fragment>
    const term = ref.serverLabel && (glossaryEntry(ref.serverLabel) ?? glossaryEntry('Remote server'))
    if (term) {
      seen.add(term)
      const label = typeof text === 'string' && part === ref.serverLabel ? language.translate(serverName(part)) : part
      return <Readout key={i} className="lessonTerm" data-card-ref={ref.key} aria-label={label} {...term}>{label}</Readout>
    }
    const local = ref.face && title(ref.face)
    const label = typeof text === 'string' && ref.face && local && local !== printedTitle(ref.face)
      ? (part === identityName(printedTitle(ref.face)) ? identityName(local, printedTitle(ref.face)) : local) : part
    const where = [...new Set(ref.copies.map(c => language.translate(c.location)))].join(' · ')
    return <button key={i} className="boardRef" type="button" data-card-ref={ref.key}
      aria-label={t('Locate {name}', { name: label })} aria-description={where}>{label}</button>
  })
})

export function useLessonNames() {
  return useLanguage().names
}
