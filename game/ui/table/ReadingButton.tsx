import { useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import type { Reading } from '../../story/cardReadings.ts'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { CardReading } from './CardReading.tsx'

export const examples: Reading[] = [
  { card: 'sure_gamble', part: 'cost' },
  { card: 'offworld_office', part: 'points' },
  { card: 'cleaver', part: 'break' },
  { card: 'carmen', part: 'type' },
  { card: 'whitespace', part: 'lines' },
  { card: 'conduit', part: 'counter' },
]

// Keep the explanation independent of the selected card and the pending
// move. Reading Conduit while targeting R&D must leave R&D selected.
export function ReadingButton({ lesson, named }: { lesson: Reading; named?: boolean }) {
  const [show, setShow] = useState(false)
  const title = cards[lesson.card].title
  const label = 'Explain ' + title
  return <>
    <button className="explainCard" aria-label={label} aria-haspopup="dialog" onClick={() => setShow(true)}>
      <Glyph name="guide" />{named ? title : 'Explain'}
    </button>
    {show && createPortal(
      <Modal wide label={label} close={() => setShow(false)}>
        <CardReading lesson={lesson} />
      </Modal>, document.body
    )}
  </>
}
