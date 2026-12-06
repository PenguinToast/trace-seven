import { useLanguage } from '../i18n/language.tsx'
import { useId, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { cardReadings, type Note, type Reading } from '../../story/cardReadings.ts'
import { useCardArt } from '../cards/artwork.ts'
import { fullArt } from '../cards/cardArt.ts'
import { keywordText } from './keywordText.tsx'
import { LessonText } from './LessonText.tsx'
import './cardReading.css'

function region([x, y, width, height]: number[]) {
  return { x: x + '%', y: y + '%', width: width + '%', height: height + '%', rx: 4 }
}

// Enlarge tricky printed symbols directly from the scan. Longer passages
// reflow over the illustration so they stay legible even on a small phone.
export function PrintZoom({ art, box: [x, y, w, h], value }: { art: string; box: Note['boxes'][number]; value?: string }) {
  return <svg className="readingExcerpt" role="img" aria-label={value} aria-hidden={!value || undefined}
    viewBox={[x * 5, y * 7, w * 5, h * 7].join(' ')}>
    <image href={art} width="500" height="700" />
  </svg>
}

function Excerpt({ note, art, rules }: { note: Note; art: string; rules: string }) {
  const { excerpt } = note
  if (!excerpt) return null
  if (excerpt === 'zoom') return <PrintZoom art={art} box={note.boxes[0]} />
  const quote = excerpt === 'all' ? rules : 'line' in excerpt ? rules.split('\n')[excerpt.line] : excerpt.quote
  return <span className="readingExcerpt">{keywordText(quote)}</span>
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
  const cardArt = useCardArt()
  const card = cards[cardId]
  return (
    <span className="readingArt" data-type={card.type}>
      <img src={fullArt(cardArt(card.art))} alt="" />
      <svg aria-hidden="true">
        <mask id={mask}>
          <rect width="100%" height="100%" fill="white" />
          {note.boxes.map((box, i) => <rect key={i} {...region(box)} fill="black" />)}
        </mask>
        <rect width="100%" height="100%" mask={`url(#${mask})`} fill="#02132189" />
        <g key={cardId + '/' + note.label} className="readingRing">
          {note.boxes.map((box, i) => <rect key={i} {...region(box)} pathLength={100} />)}
        </g>
        {targets}
      </svg>
      {children}
    </span>
  )
}

export function CardReading({ lesson }: { lesson: Reading }) {
  const { card: localize } = useLanguage()
  const cardArt = useCardArt()
  const card = cards[lesson.card]
  const art = fullArt(cardArt(card.art))
  const parts = Object.entries(cardReadings[lesson.card])
  const [selected, select] = useState<string>(lesson.part)
  const [current, note] = parts.find(([key]) => key === selected) ?? parts[0]

  return (
    <div className="cardReading">
      <MarkedArt cardId={lesson.card} note={note} targets={
        // Smaller regions such as Conduit's click cost sit above the paragraph.
        parts.toReversed().map(([key, part]) =>
          <g key={key} className="readingTarget" onClick={() => select(key)}>
            {part.boxes.map((box, i) => <rect key={i} {...region(box)} />)}
          </g>
        )
      }>
        <Excerpt note={note} art={art} rules={card.text} />
      </MarkedArt>
      <div className="readingCopy">
        <h2>{localize(card).title}</h2>
        <div className="readingParts" role="group" aria-label="Parts of the card">
          {parts.map(([key, part]) =>
            <button key={key} aria-pressed={key === current} onClick={() => select(key)}>{part.label}</button>
          )}
        </div>
        {/* Reserve space for the longest note so the card and buttons stay put. */}
        <div className="readingHelp">
          {parts.map(([key, part]) => <div key={key} aria-hidden="true">{part.help}</div>)}
          <div aria-live="polite"><LessonText key={current}>{note.help}</LessonText></div>
        </div>
      </div>
    </div>
  )
}
