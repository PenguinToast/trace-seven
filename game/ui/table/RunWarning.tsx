import { useEffect, useId, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import type { Message } from '../../engine/messages.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Modal, richText } from '../shared.tsx'
import { Readout } from './Readout.tsx'
import type { TableControls } from './useTableControls.ts'
import './runWarning.css'

function WarningText({ reason }: { reason: Message }) {
  const { translate } = useLanguage()
  return <span className="runWarningText">{translate(reason).split('\n').map((line, i) =>
    <span key={i}>{richText(line)}</span>)}</span>
}

// Keep the tooltip a sibling of the command so a tap on the icon
// explains the warning without activating anything.
export function WarnedRun({ reason, children }: { reason: Message; children: ReactNode }) {
  const { t } = useLanguage()
  return <div className="warnedRun">
    {children}
    <Readout className="bare runWarningTip" label="Run warning" heading={t('No run will start')}
      help={<WarningText reason={reason} />}>
      <Glyph name="badPub" />
    </Readout>
  </div>
}

export function ConfirmRun({ prompt }: { prompt: NonNullable<TableControls['runPrompt']> }) {
  const { t, title } = useLanguage()
  const art = useCardArt()
  const { action, reason, close, confirm } = prompt
  const face = { uid: action.card ?? '', id: action.id }
  const name = face.id ? title(face) : t('Run warning')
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
        {action.id && <img alt="" src={art(cards[action.id].art)} />}
        <div><h2>{name}</h2><strong><Glyph name="badPub" />{warning}</strong></div>
      </header>
      <div id={reasonId}><WarningText reason={reason} /></div>
      <footer>
        <button autoFocus onClick={close}>{t('Cancel')}</button>
        <button className="warn" aria-describedby={reasonId} disabled={!ready}
          onClick={e => { if (e.detail <= 1) confirm() }}>
          {action.kind === 'play' ? t('Play anyway') : t('Use anyway')}
        </button>
      </footer>
    </div>
  </Modal>
}
