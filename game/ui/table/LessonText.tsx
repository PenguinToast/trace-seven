import { catalogKey } from '../i18n/messages.ts'
import { serverName } from '../../engine/messages.ts'
import type { MessagePart } from '../i18n/log.ts'
import { display, type DisplayText } from '../i18n/slots.ts'
import { memo } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { identityName, originalIdentityName, title as printedTitle } from '../cards/names.ts'
import { Glyph, type IconName } from '../icons.tsx'
import { linkedText, linkLabel, type ProsePart } from '../linkedText.tsx'
import type { References } from './boardReferences.ts'
import { keywordParts } from './keywordText.tsx'
import { glossaryEntry, type Term } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'

type Props = { references?: References; namesOnly?: boolean }
const icons = /(\{(?:launch|info|click|replay|chevrons|check|pause)\})/

// Translated instructions retain canonical card names. Split the sentence
// after translation so languages can put the links in a different order.
// Only the current view can provide a target for a board highlight.
export const LessonText = memo(function LessonText({ children, values, ...props }: Props & { children: string; values?: Record<string, DisplayText | number> }) {
  const { t } = useLanguage()
  return <LessonContent {...props} localizeNames source={children}>{t(catalogKey(children), values)}</LessonContent>
})

// Only free-form lessons need to recover links by spelling. For structured
// captions, follow each public reference through the current seat’s view.
export const LessonContent = memo(function LessonContent({ children: text, references, namesOnly, localizeNames, source }: Props & { children: string | MessagePart[]; localizeNames?: boolean; source?: string }) {
  const language = useLanguage()
  const { title, t, names } = language
  const seen = new Set<Term>()
  const render = (part: string) => part.split(icons).flatMap<ProsePart>((chunk, i) =>
    i % 2 ? <Glyph name={chunk.slice(1, -1) as IconName} />
      : namesOnly ? chunk : keywordParts(chunk, seen, language, source))
  const parts = typeof text === 'string'
    ? references?.split(text) ?? [{ text }]
    : text.map(part => ({ text: part.text, ref: references?.resolve(part) }))
  return linkedText(parts.flatMap<ProsePart>(({ text: part, ref }, i) => {
    if (!ref) return render(localizeNames ? names(part) : part)
    const term = ref.serverLabel && (glossaryEntry(ref.serverLabel) ?? glossaryEntry('Remote server'))
    if (term) {
      seen.add(term)
      const label = typeof text === 'string' && part === ref.serverLabel ? language.translate(serverName(part)) : part
      return (before, after) => <Readout key={i} className="lessonTerm" data-card-ref={ref.key} aria-label={label} {...term}>
        {linkLabel(label, before, after)}
      </Readout>
    }
    const local = ref.face && title(ref.face)
    const label = typeof text === 'string' && ref.face && local && local !== printedTitle(ref.face)
      ? (part === originalIdentityName(printedTitle(ref.face)) ? identityName(local, ref.face) : local) : part
    const where = [...new Set(ref.copies.map(c => language.translate(c.location)))].join(' · ')
    return (before, after) => <button key={i} className="boardRef" type="button" data-card-ref={ref.key}
      aria-label={t('Locate {name}', { name: display(label) })} aria-description={where}>{linkLabel(label, before, after)}</button>
  }), language.locale)
})

export function useLessonNames() {
  return useLanguage().names
}
