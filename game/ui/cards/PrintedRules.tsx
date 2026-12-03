import { Fragment, memo, type ReactNode } from 'react'
import type { Emphasis } from './printedEmphasis.ts'
import { keywordText } from '../table/keywordText.tsx'
import { SystemRules } from './SystemRules.tsx'
import { systemPrintingForId } from './systemArt.ts'
import type { Term } from '../table/lessonTerms.ts'

// Build-time emphasis spans refer to unexpanded credit, click and other
// symbols. Render the canonical text as React nodes, never catalog HTML.
declare const CARD_EMPHASIS: Emphasis

export const PrintedRules = memo(function PrintedRules({ id, face, rules }: { id: string; face?: number; rules: string }) {
  const print = systemPrintingForId(id)
  if (print) return <SystemRules print={print} />
  const spans = CARD_EMPHASIS[id + '/' + (face ?? 0)] ?? []
  let start = 0
  return rules.split('\n').map((line, i) => {
    const seen = new Set<Term>()
    const excerpt = (from: number, to: number) => keywordText(rules.slice(from, to), seen)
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
    return <p key={i} data-item={line.startsWith('•') || line.startsWith('[subroutine]') || undefined}>{content}</p>
  })
})
