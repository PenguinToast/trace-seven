import { cardLabel } from '../cards/names.ts'
import { catalogKey, type Locale } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useId, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { cardReadings, type Note, type Reading } from '../../story/cardReadings.ts'
import { translatedPrinting } from '../cards/artwork.ts'
import { CardPrint } from '../cards/CardPrint.tsx'
import { fullArt } from '../cards/cardArt.ts'
import { LessonContent, LessonText } from './LessonText.tsx'
import './cardReading.css'

function region([x, y, width, height]: number[]) {
  return { x: x + '%', y: y + '%', width: width + '%', height: height + '%', rx: 4 }
}

// The second paragraph of Conduit moves when the first one wraps.
// Percentages measured on the localized System Gateway images, in order
// of the paragraph top, width of the run instruction and paragraph bottom.
const conduitRun: Record<Exclude<Locale, 'en'>, [number, number, number]> = {
  ca: [73.5, 49, 87], de: [70.5, 58, 81], es: [72.5, 55, 86], fr: [73.5, 54, 86],
  it: [73.5, 62, 84], ja: [70.5, 29, 81], ko: [72.5, 69, 85], pl: [72.5, 49, 86],
  pt: [74.5, 45, 85.5], ru: [73.5, 46, 87], 'zh-Hans': [70.75, 39, 82], 'zh-Hant': [71, 36.5, 83],
}

// Lessons always show the annotated stock printing. Derive both the
// highlight and its hit region from the lesson and language so opening the
// HD image or choosing an alternate printing for the table can't move either.
function readingBoxes(note: Note, locale: Locale): Note['boxes'] {
  if (locale === 'en') return note.boxes
  const { sure_gamble, conduit } = cardReadings
  const gain: Note['boxes'][number] = [8, 66, 32, 6]
  if (note === sure_gamble.effect) return [gain]
  if (note === sure_gamble.cost) return [note.boxes[0], gain]
  if (note === sure_gamble.type) return [[8, 60, 31, 5]]
  if (note === sure_gamble.flavor) return [[8, 72, 84, 14]]
  if (note === conduit.install) return [note.boxes[0], [8, 54, 40, 6]]
  const [y, width, bottom] = conduitRun[locale]
  if (note === conduit.counter) return [[8, 62, 84, y - 62]]
  if (note === conduit.run) return [[8, y, width, 3.5]]
  if (note === conduit.extra) return [[8, y, 84, bottom - y]]
  return note.boxes
}

// Enlarge tricky printed symbols directly from the scan. Longer passages
// reflow over the illustration so they stay legible even on a small phone.
export function PrintZoom({ art, box: [x, y, w, h], value }: { art: string; box: Note['boxes'][number]; value?: string }) {
  return <svg className="readingExcerpt" role="img" aria-label={value} aria-hidden={!value || undefined}
    viewBox={[x * 5, y * 7, w * 5, h * 7].join(' ')}>
    <image href={art} width="500" height="700" />
  </svg>
}

function Excerpt({ note, art, cardId }: { note: Note; art: string; cardId: Reading['card'] }) {
  const { locale, card } = useLanguage()
  const { excerpt } = note
  if (!excerpt) return null
  // The English scan has fixed zoom bounds. Other printings wrap and
  // position the cost differently, so reflow the complete instruction.
  if (excerpt === 'zoom' && locale === 'en') return <PrintZoom art={art} box={note.boxes[0]} />
  const quote = excerpt === 'zoom' ? note.cue : typeof excerpt === 'object' && 'quote' in excerpt ? excerpt.quote : undefined
  if (quote) return <span className="readingExcerpt"><LessonText>{quote}</LessonText></span>
  const original = cards[cardId]
  const section = (rules: string) => typeof excerpt === 'object' && 'line' in excerpt ? rules.split('\n')[excerpt.line] : rules
  return <span className="readingExcerpt">
    <LessonContent source={section(original.text)}>{section(card(original).text)}</LessonContent>
  </span>
}

export function readingNote(lesson: Reading): Note {
  const parts: Record<string, Note> = cardReadings[lesson.card]
  return parts[lesson.part]
}

// Use the same printed regions in the course opener, the live step and the
// full inspector. Only the inspector adds interactive regions and excerpts.
export function MarkedArt({ cardId, note, targets, children }: {
  cardId: Reading['card']; note: Note; targets?: ReactNode; children?: ReactNode
}) {
  const mask = useId()
  const card = cards[cardId]
  const { locale } = useLanguage()
  const art = translatedPrinting(locale, card.code) ?? card.art
  const boxes = readingBoxes(note, locale)
  return (
    <span className="readingArt" data-type={card.type}>
      <CardPrint art={art} />
      <svg aria-hidden="true">
        <mask id={mask}>
          <rect width="100%" height="100%" fill="white" />
          {boxes.map((box, i) => <rect key={i} {...region(box)} fill="black" />)}
        </mask>
        <rect width="100%" height="100%" mask={`url(#${mask})`} fill="#02132189" />
        <g key={cardId + '/' + note.label} className="readingRing">
          {boxes.map((box, i) => <rect key={i} {...region(box)} pathLength={100} />)}
        </g>
        {targets}
      </svg>
      {children}
    </span>
  )
}

export function CardReading({ lesson }: { lesson: Reading }) {
  const { card: localize, locale, t } = useLanguage()
  const card = cards[lesson.card]
  const art = fullArt(translatedPrinting(locale, card.code) ?? card.art)
  const parts = Object.entries(cardReadings[lesson.card])
  const [selected, select] = useState<string>(lesson.part)
  const [current, note] = parts.find(([key]) => key === selected) ?? parts[0]

  return (
    <div className="cardReading">
      <MarkedArt cardId={lesson.card} note={note} targets={
        // Smaller regions such as Conduit's click cost sit above the paragraph.
        parts.toReversed().map(([key, part]) =>
          <g key={key} className="readingTarget" onClick={() => select(key)}>
            {/* Sure Gamble highlights both paying and gaining, but tapping the gain selects Effect. */}
            {(part === cardReadings.sure_gamble.cost ? [part.boxes[0]] : readingBoxes(part, locale))
              .map((box, i) => <rect key={i} {...region(box)} />)}
          </g>
        )
      }>
        <Excerpt note={note} art={art} cardId={lesson.card} />
      </MarkedArt>
      <div className="readingCopy">
        <h2>{cardLabel(localize(card).title)}</h2>
        <div className="readingParts" role="group" aria-label={t('Parts of the card')}>
          {parts.map(([key, part]) =>
            <button key={key} aria-pressed={key === current} onClick={() => select(key)}>{t(catalogKey(part.label))}</button>
          )}
        </div>
        {/* Reserve space for the longest note so the card and buttons stay put. */}
        <div className="readingHelp">
          {parts.map(([key, part]) => <div key={key} aria-hidden="true">{t(catalogKey(part.help))}</div>)}
          <div aria-live="polite"><LessonText key={current}>{note.help}</LessonText></div>
        </div>
      </div>
    </div>
  )
}
