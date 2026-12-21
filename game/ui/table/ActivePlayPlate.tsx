import { cardLabel } from '../cards/names.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { memo, useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { useFaceArt } from './presentation.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText } from '../shared.tsx'
import { currentRule } from './currentRules.ts'
import type { ChoiceLink } from './choiceLinks.ts'
import type { ActiveLockdown } from './lockdown.ts'
import './lockdown.css'

// Both ends open the same public card without changing a pending selection.
type Plate = { covered?: boolean } & (
  { lockdown: ActiveLockdown; warning?: boolean; current?: never; links?: never } |
  { current: Face; links: ChoiceLink[]; lockdown?: never; warning?: never }
)
export const ActivePlayPlate = memo(function ActivePlayPlate({ lockdown, current, warning, covered, links }: Plate) {
  const language = useLanguage()
  const { t, translate, text, title } = language
  const faceArt = useFaceArt()
  const [reading, read] = useState(false)
  const face = lockdown ? lockdown.face : current
  const card = cards[face.id!]
  const name = title(face)
  const art = faceArt(face)
  const rule = current && currentRule(current.id!)
  const trigger = lockdown ? translate(lockdown.trigger) : rule && translate(rule[0])
  const effect = lockdown ? translate(lockdown.warning) : rule && translate(rule[1])
  const target = current && (current.id === 'targeted_marketing' || current.id === 'media_blitz')
    ? links?.find(link => link.from.key === current.uid)?.to : undefined
  const named = target?.face && target.name
  const status = lockdown ? t('Until next Corp turn') : t(card.side === 'corp' ? 'Corp' : 'Runner') + ' · ' + t('Active current')
  const stats = current && cardStats(current, { language })
  const note = [trigger && text(trigger), named ?? (effect && text(effect)), status,
    ...stats?.map(stat => stat.description) ?? []].filter(Boolean).join(' · ')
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
        {current ? <>
          <span className="currentTitle">
            <span className="activePlayStatus">{t(card.side === 'corp' ? 'Corp' : 'Runner')} · {t('current')}</span>
            <span className="activePlayName">{cardLabel(name)}</span>
          </span>
          {trigger && effect && <span className="currentRule">
            <span className="activePlayStatus">{richText(trigger)}</span>
            <span className="currentEffect">{named ? cardLabel(named) : richText(effect)}</span>
          </span>}
          <Glyph name="info" />
        </> : <>
          <Glyph name="lock" />
          <span className="activePlayName">{cardLabel(name)}</span>
          <span className="activePlayStatus">{status}</span>
        </>}
      </>}
    </button>
    {reading && createPortal(<Modal label={cardLabel(name)} wide close={() => read(false)}>
      <Details card={card} face={face} actions={named &&
        <p>{t('Chosen card')} · <bdi>{cardLabel(named)}</bdi></p>} />
    </Modal>, document.body)}
  </>
})
