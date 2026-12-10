import { useLayoutEffect, useRef } from 'react'
import type { Face } from '../../types.ts'
import { AbilityLimitDetails } from '../cards/AbilityLimits.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { TokenSummary } from '../cards/CardTokens.tsx'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { HostButton, hostedStatus } from './HostedCards.tsx'
import { spec, useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './choiceReader.css'

// Keep the decision and its targets live. Only an explicit request for
// the full card opens a modal, independent of the prompt's source.
export function ChoiceReader({ face, board, close }: { face: Face; board: BoardControls; close: () => void }) {
  const language = useLanguage()
  const { t, title } = language
  const art = useFaceArt()(face)
  const rules = spec(face)?.text
  const button = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    if (document.activeElement?.matches(':focus-visible')) button.current?.focus({ preventScroll: true })
  }, [])
  return (
    <aside className="choiceReader" aria-label={t('Inspect') + ' · ' + title(face)}>
      <button ref={button} className="bare readerTitle" aria-haspopup="dialog"
        aria-label={t('View full card') + ' · ' + title(face)} onClick={() => board.open('readCard')}>
        {art && <img src={art} alt="" />}
        <span>{title(face)}</span> <Glyph name="launch" />
      </button>
      <button className="bare closeReader" aria-label={t('Close')} onClick={close}><Glyph name="close" /></button>
      <div className="readerRules" tabIndex={0}>
        <TokenSummary stats={cardStats(face, { strength: true, language })} />
        <AbilityLimitDetails face={face} />
        {face.hostedState && <small>{hostedStatus(face, t)}</small>}
        {!!face.hosted?.length && <HostButton face={face} controls={board} inline />}
        {face.id && rules && <div className="printedRules"><PrintedRules id={face.id} face={face.face} rules={rules} /></div>}
      </div>
    </aside>
  )
}
