import { cardLabel } from '../cards/names.ts'
import { UnavailableDetails } from '../cards/Unavailable.tsx'
import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { AbilityLimitDetails } from '../cards/AbilityLimits.tsx'
import { cardStats, counterNames, readingFace } from '../cards/cardStats.ts'
import { StatGlyph, StrengthReadout, TokenSummary } from '../cards/CardTokens.tsx'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { HostButton, hostedStatus } from './HostedCards.tsx'
import { definitionText, glossaryEntry } from './lessonTerms.ts'
import { spec, useFaceArt } from './presentation.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'
import './choiceReader.css'

// Keep the decision and its targets live. Only an explicit request for
// the full card opens a modal, independent of the prompt's source.
export function ChoiceReader({ face, board, close }: { face: Face; board: BoardControls; close: () => void }) {
  const language = useLanguage()
  const { t, title } = language
  const print = readingFace(face)
  const art = useFaceArt()(print)
  const card = spec(print)
  const stats = cardStats(face, { strength: true, language })
  const badges = stats.filter(s => s.kind === 'strength' || Object.hasOwn(counterNames, s.kind)).slice(0, 2)
  const button = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    if (document.activeElement?.matches(':focus-visible')) button.current?.focus({ preventScroll: true })
  }, [])
  return (
    <aside className="choiceReader" data-ice={cards[print.id ?? '']?.type === 'ice' || undefined}
      aria-label={t('Inspect') + ' · ' + title(print)}>
      <button ref={button} className="bare readerTitle" aria-haspopup="dialog"
        aria-label={t('View full card') + ' · ' + title(print)} onClick={() => board.open('readCard')}>
        {art && <span className="readerArt"><img src={art} alt="" /></span>}
        <span>{cardLabel(title(print))}</span> <Glyph name="launch" />
      </button>
      <div className="readerStats">
        {badges.map(({ kind, count, description }) => {
          if (kind === 'strength') return <StrengthReadout key={kind} face={face} compact />
          const term = glossaryEntry(kind === 'badPub' ? 'Bad publicity' : counterNames[kind] ?? kind)
          return <Readout key={kind} className="bare" label={description} localizedLabel
            help={term && <>{definitionText(term, language)}</>}>
            <span className="tokenSummaryItem" data-stat={kind}><StatGlyph kind={kind} />{count}</span>
          </Readout>
        })}
      </div>
      <button className="bare closeReader" aria-label={t('Close')} onClick={close}><Glyph name="close" /></button>
      <div className="readerRules" tabIndex={0}>
        <TokenSummary stats={stats.filter(s => !badges.includes(s))} />
        <AbilityLimitDetails face={face} />
        <UnavailableDetails face={face} />
        {face.hostedState && <small>{hostedStatus(face, t)}</small>}
        {!!face.hosted?.length && <HostButton face={face} controls={board} inline />}
        {print.id && card?.text && <div className="printedRules"><PrintedRules id={print.id} face={print.face} rules={card.text} /></div>}
      </div>
    </aside>
  )
}
