import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { cards } from '../../catalog.ts'
import type { BoardEvent, PsiBid } from '../../types.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { keywordText } from './keywordText.tsx'
import './psiPanel.css'

export function PsiPanel({ bid, sealed }: { bid: PsiBid; sealed: boolean }) {
  const { t, phrase, card: localize } = useLanguage()
  const [detail, inspect] = useState(false)
  const card = cards[bid.id]
  return <section className="psiPanel" aria-label={t('Secret bid')}>
    <header>
      <button className="bare" data-preview={card.art} aria-haspopup="dialog" onClick={() => inspect(true)}>
        {localize(card).title} <Glyph name="info" />
      </button>
      {keywordText('Psi game')}
    </header>
    <div className="psiStakes">
      <span>{phrase('Match', 'Bids match')}</span><span>{keywordText(bid.match)}</span>
      <span>{phrase('Differ', 'Bids differ')}</span><span>{keywordText(bid.differ)}</span>
    </div>
    <div className="psiRule">{sealed && t('Corp bid sealed.') + ' '}{t('Both players pay their bids.')}</div>
    {detail && <Modal close={() => inspect(false)}><Details card={card} /></Modal>}
  </section>
}

export function PsiResult({ event, nextChoice }: {
  event: Extract<BoardEvent, { kind: 'psi' }>
  nextChoice: boolean
}) {
  const { t, card: localize } = useLanguage()
  const card = cards[event.id]
  const equal = event.corp === event.runner
  const effect = event.effect || (equal ? 'Bids match' : 'Bids differ')
  return <section className="psiResult" role="status" aria-label={t('Revealed bids')}>
    <div className="psiTickets">
      <span className="corp">{t('Corp')} <b>{richText(t(event.corp + '₡'))}</b></span>
      <b aria-label={equal ? t('matches') : t('differs from')}>{equal ? '=' : '≠'}</b>
      <span className="runner">{t('Runner')} <b>{richText(t(event.runner + '₡'))}</b></span>
    </div>
    {!nextChoice && <div className="psiEffect" data-preview={card.art}>
      {!effect.includes(card.title) && localize(card).title + ' · '}{t(effect)}
    </div>}
  </section>
}
