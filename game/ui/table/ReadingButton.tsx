import { cardLabel } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import type { Reading } from '../../story/cardReadings.ts'
import { useCardArt } from '../cards/artwork.ts'
import { fullArt } from '../cards/cardArt.ts'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { LessonText } from './LessonText.tsx'
import type { References } from './boardReferences.ts'
import { CardReading, MarkedArt, PrintZoom, readingNote } from './CardReading.tsx'

export const examples: Reading[] = [
  { card: 'hedge_fund', part: 'cost' },
  { card: 'sure_gamble', part: 'cost' },
  { card: 'offworld_office', part: 'points' },
  { card: 'superconducting_hub', part: 'points' },
  { card: 'palisade', part: 'stop' },
  { card: 'cleaver', part: 'break' },
  { card: 'carmen', part: 'type' },
  { card: 'whitespace', part: 'lines' },
  { card: 'conduit', part: 'counter' },
]

// Keep the explanation independent of the selected card and the pending
// move. Reading Conduit while targeting R&D must leave R&D selected.
export function ReadingButton({ lesson, named, preview }: { lesson: Reading; named?: boolean; preview?: boolean }) {
  const { card, t } = useLanguage()
  const [show, setShow] = useState(false)
  const title = cardLabel(card(cards[lesson.card]).title)
  const label = t('Explain {name}', { name: title })
  return <>
    <button className={preview ? 'readingPreview bare' : 'explainCard'} aria-label={label}
      aria-haspopup="dialog" title={preview ? t('Explore this card') : undefined} onClick={() => setShow(true)}>
      {preview ? <>
        <MarkedArt cardId={lesson.card} note={readingNote(lesson)} />
        <Glyph name="launch" />
      </> : <><Glyph name="guide" />{named ? title : t('Explain')}</>}
    </button>
    {show && createPortal(
      <Modal wide label={label} close={() => setShow(false)}>
        <CardReading lesson={lesson} />
      </Modal>, document.body
    )}
  </>
}

// Show the printed location and the rule in readable type beside the next
// real move. Expanding the card is for exploring other parts, never required.
export function LessonReading({ lesson, references, children }: { lesson?: Reading; references: References; children: string }) {
  const cardArt = useCardArt()
  const { locale } = useLanguage()
  // The same step can change its advice as clicks are spent. Replace the
  // sentence, including any browser-added markup, without closing the card.
  const text = <p key={locale + children} className="lessonText" id="lesson-instruction">
    <LessonText references={references}>{children}</LessonText>
  </p>
  if (!lesson) return text
  const note = readingNote(lesson)
  return <div className="lessonReading">
    <ReadingButton lesson={lesson} preview />
    <div>
      <div className="printedCue">
        {lesson.part === 'points' && <PrintZoom art={fullArt(cardArt(cards[lesson.card].art))}
          box={note.boxes[0]} value={String(cards[lesson.card].points)} />}
        <LessonText>{note.cue ?? note.label}</LessonText>
      </div>
      {text}
    </div>
  </div>
}
