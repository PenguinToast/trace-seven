import { cardLabel } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { cardMention } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import type { BoardEvent, PsiBid } from '../../types.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { displayKeywords, keywordText } from './keywordText.tsx'
import './psiPanel.css'

export function PsiPanel({ bid, sealed }: { bid: PsiBid; sealed: boolean }) {
  const language = useLanguage()
  const { t, phrase, translate } = language
  const [detail, inspect] = useState(false)
  const card = cards[bid.id]
  const match = bid.matchMessage ? translate(bid.matchMessage) : bid.match
  const differ = bid.differMessage ? translate(bid.differMessage) : bid.differ
  return <section className="psiPanel" aria-label={t('Secret bid')}>
    <header>
      <ChoiceSource face={bid} onBoard inspect={() => inspect(true)} />
      {keywordText('Psi game')}
    </header>
    <div className="psiStakes">
      <span>{phrase('Match', 'Bids match')}</span><span>{displayKeywords(match, undefined, language, bid.match)}</span>
      <span>{phrase('Differ', 'Bids differ')}</span><span>{displayKeywords(differ, undefined, language, bid.differ)}</span>
    </div>
    <div className="psiRule">{sealed && t('Corp bid sealed.') + ' '}{t('Both players pay their bids.')}</div>
    {detail && <Modal close={() => inspect(false)}><Details card={card} /></Modal>}
  </section>
}

export function PsiResult({ event, nextChoice }: {
  event: Extract<BoardEvent, { kind: 'psi' }>
  nextChoice: boolean
}) {
  const { t, card: localize, translate } = useLanguage()
  const card = cards[event.id]
  const equal = event.corp === event.runner
  const effect = event.effectMessage ? translate(event.effectMessage) : event.effect || t(equal ? 'Bids match' : 'Bids differ')
  return <section className="psiResult" role="status" aria-label={t('Revealed bids')}>
    <div className="psiTickets">
      <span className="corp">{t('Corp')} <b>{richText(event.corp + '₡')}</b></span>
      <b aria-label={equal ? t('matches') : t('differs from')}>{equal ? '=' : '≠'}</b>
      <span className="runner">{t('Runner')} <b>{richText(event.runner + '₡')}</b></span>
    </div>
    {!nextChoice && <div className="psiEffect" data-preview={card.art}>
      {!cardMention(event.effectMessage, card) && cardLabel(localize(card).title) + ' · '}{effect}
    </div>}
  </section>
}
