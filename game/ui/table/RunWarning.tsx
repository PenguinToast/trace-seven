import { cardLabel } from '../cards/names.ts'
import { pending } from '../disabled.ts'
import { useEffect, useId, useState } from 'react'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { ActionReason } from './ActionReason.tsx'
import type { TableControls } from './useTableControls.ts'
import './runWarning.css'

export function ConfirmRun({ prompt }: { prompt: NonNullable<TableControls['runPrompt']> }) {
  const { t, title, label } = useLanguage()
  const art = useCardArt()
  const { action, reason, close, confirm } = prompt
  const face = { uid: action.card ?? '', id: action.id }
  const site = action.pickPurpose === 'run'
  const name = site ? label(action) : face.id ? cardLabel(title(face)) : t('Run warning')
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
      <div id={reasonId}><ActionReason reason={reason} /></div>
      <footer>
        <button autoFocus onClick={close}>{t('Cancel')}</button>
        <button className="warn" aria-describedby={reasonId + '-heading ' + reasonId} disabled={pending(!ready)}
          onClick={e => { if (e.detail <= 1) confirm() }}>
          {site ? t('Choose anyway') : action.kind === 'play' ? t('Play anyway') : t('Use anyway')}
        </button>
      </footer>
    </div>
  </Modal>
}
