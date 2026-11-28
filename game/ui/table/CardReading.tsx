import { useId, useState } from 'react'
import { cards } from '../../catalog.ts'
import { cardReadings, type Note, type Reading } from '../../story/cardReadings.ts'
import { fullArt } from '../cards/cardArt.ts'
import { keywordText } from './keywordText.tsx'
import { LessonText } from './LessonText.tsx'
import './cardReading.css'

function region([x, y, width, height]: number[]) {
  return { x: x + '%', y: y + '%', width: width + '%', height: height + '%', rx: 4 }
}

// Enlarge tricky printed symbols directly from the scan. Longer passages
// reflow over the illustration so they stay legible even on a small phone.
function Excerpt({ note, art, rules }: { note: Note; art: string; rules: string }) {
  const { excerpt } = note
  if (!excerpt) return null
  if (excerpt === 'zoom') {
    const [x, y, w, h] = note.boxes[0]
    return <svg className="readingExcerpt" aria-hidden="true" viewBox={[x * 5, y * 7, w * 5, h * 7].join(' ')}>
      <image href={art} width="500" height="700" />
    </svg>
  }
  const quote = excerpt === 'all' ? rules : 'line' in excerpt ? rules.split('\n')[excerpt.line] : excerpt.quote
  return <div className="readingExcerpt">{keywordText(quote)}</div>
}

export function CardReading({ lesson }: { lesson: Reading }) {
  const mask = useId()
  const card = cards[lesson.card]
  const art = fullArt(card.art)
  const parts = Object.entries(cardReadings[lesson.card])
  const [selected, select] = useState<string>(lesson.part)
  const [current, note] = parts.find(([key]) => key === selected) ?? parts[0]

  return (
    <div className="cardReading">
      <div className="readingArt" data-type={card.type}>
        <img src={art} alt="" />
        <svg aria-hidden="true">
          <mask id={mask}>
            <rect width="100%" height="100%" fill="white" />
            {note.boxes.map((box, i) => <rect key={i} {...region(box)} fill="black" />)}
          </mask>
          <rect width="100%" height="100%" mask={`url(#${mask})`} fill="#02132189" />
          <g key={current} className="readingRing">
            {note.boxes.map((box, i) => <rect key={i} {...region(box)} />)}
          </g>
          {/* The buttons below offer the same choices by keyboard. A smaller
              region like Conduit's click cost sits above its paragraph. */}
          {parts.toReversed().map(([key, part]) =>
            <g key={key} className="readingTarget" onClick={() => select(key)}>
              {part.boxes.map((box, i) => <rect key={i} {...region(box)} />)}
            </g>
          )}
        </svg>
        <Excerpt note={note} art={art} rules={card.text} />
      </div>
      <div className="readingCopy">
        <h2>{card.title}</h2>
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
