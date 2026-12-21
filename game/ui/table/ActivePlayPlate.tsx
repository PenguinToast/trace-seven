import { cardLabel } from '../cards/names.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { useFaceArt } from './presentation.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText } from '../shared.tsx'
import type { ActiveLockdown } from './lockdown.ts'
import './lockdown.css'

// Both ends open the same public card without changing a pending selection.
type Plate = { covered?: boolean } & (
  { lockdown: ActiveLockdown; warning?: boolean; current?: never } |
  { current: Face; lockdown?: never; warning?: never }
)
export function ActivePlayPlate({ lockdown, current, warning, covered }: Plate) {
  const language = useLanguage()
  const { t, translate, text, card: localize, title } = language
  const faceArt = useFaceArt()
  const [reading, read] = useState(false)
  const face = lockdown ? lockdown.face : current
  const card = localize(cards[face.id!])
  const name = title(face)
  const art = faceArt(face)
  const trigger = lockdown && translate(lockdown.trigger)
  const effect = lockdown && translate(lockdown.warning)
  const status = lockdown ? t('Until next Corp turn') : t(card.side === 'corp' ? 'Corp' : 'Runner') + ' · ' + t('Active current')
  const stats = current && cardStats(current, { language })
  const note = effect ? [trigger, text(effect), status].join(' · ')
    : [status, ...stats?.map(stat => stat.description) ?? []].join(' · ')
  return <>
    <button type="button" className={warning ? 'lockdownWarning' : current ? 'activePlayDock currentDock' : 'activePlayDock lockdownDock'}
      inert={covered} data-play-source={warning ? undefined : face.uid}
      data-current={current && card.side} data-uid={current?.uid}
      data-choice-end={warning ? undefined : face.uid}
      data-preview={art} data-action-note={note} aria-haspopup="dialog"
      aria-label={t('Inspect {0}', { 0: name })} aria-description={note}
      onClick={() => read(true)}>
      {warning ? <span id="lockdown-effect" aria-live="polite">
        <span className="lockdownTrigger">{trigger}</span>
        <span>{effect && richText(effect)}</span>
      </span> : <>
        <img className="activePlayArt" src={art} alt="" draggable={false} />
        {stats && <CardTokens stats={stats} />}
        {lockdown && <Glyph name="lock" />}
        <span className="activePlayName">{cardLabel(name)}</span>
        <span className="activePlayStatus">{status}</span>
        {current && <Glyph name="info" />}
      </>}
    </button>
    {reading && createPortal(<Modal label={cardLabel(name)} wide close={() => read(false)}>
      <Details card={card} face={face} />
    </Modal>, document.body)}
  </>
}
