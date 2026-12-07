import type { MessageValues } from '../i18n/messages.ts'
import { Fragment, memo } from 'react'
import { cards } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { identityName, nameKey, title as printedTitle } from '../cards/names.ts'
import { Glyph, type IconName } from '../icons.tsx'
import { richText } from '../richText.tsx'
import type { References } from './boardReferences.ts'
import { displayKeywords } from './keywordText.tsx'
import { glossaryEntry, type Term } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'

type Props = { children: string; references?: References; namesOnly?: boolean }
const printings = new Map(Object.values(cards).map(c => [nameKey(c.title), c]))
const icons = /(\{(?:launch|info|click|diamond|replay|chevrons|check|pause)\})/

// Translated instructions retain canonical card names. Split the sentence
// after translation so languages can put the links in a different order.
// Only the current view can provide a target for a board highlight.
export const LessonText = memo(function LessonText({ children, values, ...props }: Props & { values?: MessageValues }) {
  const { t } = useLanguage()
  return <LessonContent {...props}>{t(children, values)}</LessonContent>
})

// Replays already have a localized caption with public card and server slots.
export const LessonContent = memo(function LessonContent({ children: text, references, namesOnly }: Props) {
  const { title, t, locale } = useLanguage()
  const localizeNames = useLessonNames()
  const seen = new Set<Term>()
  const render = (part: string) => part.split(icons).map((chunk, i) =>
    <Fragment key={i}>{i % 2 ? <Glyph name={chunk.slice(1, -1) as IconName} />
      : namesOnly ? richText(chunk) : displayKeywords(chunk, seen, locale === 'en' ? undefined : t)}</Fragment>)
  const parts = references?.split(text) ?? [{ text }]
  return parts.map(({ text: part, ref }, i) => {
    if (!ref) return <Fragment key={i}>{render(localizeNames(part))}</Fragment>
    const term = ref.serverLabel && (glossaryEntry(ref.serverLabel) ?? glossaryEntry('Remote server'))
    if (term) {
      seen.add(term)
      const label = part === ref.serverLabel ? t(part) : part
      return <Readout key={i} className="lessonTerm" data-card-name={part} aria-label={label} {...term}>{label}</Readout>
    }
    const local = ref.face && title(ref.face)
    const label = ref.face && local && local !== printedTitle(ref.face)
      ? (part === identityName(printedTitle(ref.face)) ? identityName(local) : local) : part
    const where = [...new Set(ref.copies.map(c => t(c.location)))].join(' · ')
    return <button key={i} className="boardRef" type="button" data-card-name={part}
      aria-label={t('Locate {name}', { name: label })} aria-description={where}>{label}</button>
  })
})

const printedNames = new RegExp('(?<![\\p{Script=Latin}\\p{N}])(?:' + [...printings.keys()].sort((a, b) => b.length - a.length)
  .map(name => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/'/g, "['’ʼ]")).join('|') + ')(?![\\p{Script=Latin}\\p{N}])', 'gu')

// Labels, tooltips and other plain text can mention the same cards as linked instructions.
export function useLessonNames() {
  const { locale, card } = useLanguage()
  return (text: string) => locale === 'en' ? text : text.replace(printedNames, name => card(printings.get(nameKey(name))!).title)
}
