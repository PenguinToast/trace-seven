import { Fragment, useEffect, useId, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import type { Message } from '../../engine/messages.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { Glyph } from '../icons.tsx'
import { Modal, richText } from '../shared.tsx'
import { Readout } from './Readout.tsx'
import type { TableControls } from './useTableControls.ts'
import './runWarning.css'

export function runWarningDescription({ t, text, translate }: Language, reason: Message) {
  return t('No run will start') + ' · ' + text(translate(reason))
}

export function RunReason({ reason }: { reason: Message }) {
  const { parts } = useLanguage()
  return <span className="runWarningText">{parts(reason).map((part, i) => part.kind === 'card'
    ? <b key={i}>{part.text}</b>
    : <Fragment key={i}>{richText(part.text)}</Fragment>)}</span>
}

// Keep the tooltip a sibling of the command so a tap on the icon
// explains the warning without activating anything.
export function RunWarningTip({ reason }: { reason: Message }) {
  const { t } = useLanguage()
  const heading = useId()
  return <Readout className="bare runWarningTip" label="Run warning" aria-describedby={heading}
    heading={<span id={heading}>{t('No run will start')}</span>} help={<RunReason reason={reason} />}>
    <Glyph name="badPub" />
  </Readout>
}

export function WarnedRun({ reason, children }: { reason: Message; children: ReactNode }) {
  return <div className="warnedRun">
    {children}
    <RunWarningTip reason={reason} />
  </div>
}

export function ConfirmRun({ prompt }: { prompt: NonNullable<TableControls['runPrompt']> }) {
  const { t, title, label } = useLanguage()
  const art = useCardArt()
  const { action, reason, close, confirm } = prompt
  const face = { uid: action.card ?? '', id: action.id }
  const site = action.pickPurpose === 'run'
  const name = site ? label(action) : face.id ? title(face) : t('Run warning')
  const warning = t('No run will start')
  const reasonId = useId()
  // The dialog can put Confirm directly under the original button on
  // a phone. A second tap can look like a fresh click on that control.
  const [ready, setReady] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setReady(true), 350)
    return () => clearTimeout(timer)
  }, [])
  return <Modal close={close} label={name + ' · ' + warning}>
    <div className="confirmRun">
      <header>
        {!site && action.id && <img alt="" src={art(cards[action.id].art)} />}
        <div><h2>{name}</h2><strong id={reasonId + '-heading'}><Glyph name="badPub" />{warning}</strong></div>
      </header>
      <div id={reasonId}><RunReason reason={reason} /></div>
      <footer>
        <button autoFocus onClick={close}>{t('Cancel')}</button>
        <button className="warn" aria-describedby={reasonId + '-heading ' + reasonId} disabled={!ready}
          onClick={e => { if (e.detail <= 1) confirm() }}>
          {site ? t('Choose anyway') : action.kind === 'play' ? t('Play anyway') : t('Use anyway')}
        </button>
      </footer>
    </div>
  </Modal>
}
