import { cardLabel } from '../cards/names.ts'
import { useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText } from '../shared.tsx'
import type { ActiveLockdown } from './lockdown.ts'
import './lockdown.css'

// Both ends open the same public card without changing a pending selection.
export function LockdownPlate({ lockdown, warning, covered }: {
  lockdown: ActiveLockdown
  warning?: boolean
  covered?: boolean
}) {
  const { t, translate, text, card: localize } = useLanguage()
  const cardArt = useCardArt()
  const [reading, read] = useState(false)
  const { face } = lockdown
  const card = localize(cards[face.id!])
  const art = cardArt(card.art)
  const trigger = translate(lockdown.trigger)
  const effect = translate(lockdown.warning)
  const until = t('Until next Corp turn')
  const note = [trigger, text(effect), until].join(' · ')
  return <>
    <button type="button" className={warning ? 'lockdownWarning' : 'lockdownDock'}
      inert={covered} data-lockdown-source={warning ? undefined : face.uid}
      data-choice-end={warning ? undefined : face.uid}
      data-preview={art} data-action-note={note} aria-haspopup="dialog"
      aria-label={t('Inspect {0}', { 0: card.title })} aria-description={note}
      onClick={() => read(true)}>
      {warning ? <span id="lockdown-effect" aria-live="polite">
        <span className="lockdownTrigger">{trigger}</span>
        <span>{richText(effect)}</span>
      </span> : <>
        <img className="lockdownArt" src={art} alt="" draggable={false} />
        <Glyph name="lock" />
        <span className="lockdownName">{cardLabel(card.title)}</span>
        <span className="lockdownUntil">{until}</span>
      </>}
    </button>
    {reading && createPortal(<Modal label={cardLabel(card.title)} wide close={() => read(false)}>
      <Details card={card} face={face} />
    </Modal>, document.body)}
  </>
}
