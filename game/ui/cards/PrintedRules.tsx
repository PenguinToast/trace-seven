import { Fragment, memo, type ReactNode } from 'react'
import { cards, historicalIds } from '../../catalog.ts'
import { requestHistoricalRules } from './historicalRules.ts'
import { useLanguage } from '../i18n/language.tsx'
import { LoadingBar } from '../LoadingBar.ts'
import type { Emphasis } from './printedEmphasis.ts'
import { displayKeywords } from '../table/keywordText.tsx'
import { SystemRules } from './SystemRules.tsx'
import { systemPrintingForId } from './systemArt.ts'
import type { Term } from '../table/lessonTerms.ts'

// Build-time emphasis spans refer to unexpanded credit, click and other
// symbols. Render the canonical text as React nodes, never catalog HTML.
declare const CARD_EMPHASIS: Emphasis

export const PrintedRules = memo(function PrintedRules({ id, face, rules, english }: {
  id: string; face?: number; rules: string; english?: boolean
}) {
  const language = useLanguage()
  const { card } = language
  if (language.historicalReady === false && historicalIds.has(id)) {
    requestHistoricalRules()
    return language.failed
      ? <button type="button" onClick={language.retry}>{language.t('Try again')}</button>
      : <p role="status">{language.t('Loading…')}<LoadingBar /></p>
  }
  const print = systemPrintingForId(id)
  if (print) return <SystemRules print={print} />
  // The ranges and glossary refer to English only. Keep symbols and
  // paragraph boundaries in translations without applying English offsets.
  const original = cards[id]
  if (!english && original) {
    const local = card(original)
    const translated = face ? local.faces[face - 1]?.text ?? language.rules(rules) : local.text
    const source = face ? original.faces[face - 1]?.text ?? rules : original.text
    const lines = source.split('\n')
    if (translated !== source) return translated.split('\n').map((line, i) =>
      <p key={i} data-item={line.startsWith('•') || line.startsWith('[subroutine]') || undefined}>{displayKeywords(line, undefined, language, lines[i])}</p>)
  }
  const spans = CARD_EMPHASIS[id + '/' + (face ?? 0)] ?? []
  let start = 0
  return rules.split('\n').map((line, i) => {
    const seen = new Set<Term>()
    const excerpt = (from: number, to: number) => displayKeywords(rules.slice(from, to), seen)
    const end = start + line.length
    const content: ReactNode[] = []
    let pos = start
    for (const [at, length, Tag] of spans) {
      if (at >= end || at + length <= pos) continue
      if (at > pos) content.push(<Fragment key={pos}>{excerpt(pos, at)}</Fragment>)
      const stop = Math.min(end, at + length)
      content.push(<Tag key={at}>{excerpt(Math.max(at, pos), stop)}</Tag>)
      pos = stop
    }
    if (pos < end) content.push(<Fragment key={pos}>{excerpt(pos, end)}</Fragment>)
    start = end + 1
    return <p key={i} lang="en" data-item={line.startsWith('•') || line.startsWith('[subroutine]') || undefined}>{content}</p>
  })
})
