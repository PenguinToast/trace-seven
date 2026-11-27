import type { ReactNode } from 'react'
import type { Emphasis } from './printedEmphasis.ts'
import { text } from '../symbols.ts'

// Build-time emphasis spans refer to unexpanded credit, click and other
// symbols. Render the canonical text as React nodes, never catalog HTML.
declare const CARD_EMPHASIS: Emphasis

export function PrintedRules({ id, face, rules }: { id: string; face?: number; rules: string }) {
  const spans = CARD_EMPHASIS[id + '/' + (face ?? 0)] ?? []
  let start = 0
  return rules.split('\n').map((line, i) => {
    const end = start + line.length
    const content: ReactNode[] = []
    let pos = start
    for (const [at, length, Tag] of spans) {
      if (at >= end || at + length <= pos) continue
      if (at > pos) content.push(text(rules.slice(pos, at)))
      const stop = Math.min(end, at + length)
      content.push(<Tag key={at}>{text(rules.slice(Math.max(at, pos), stop))}</Tag>)
      pos = stop
    }
    if (pos < end) content.push(text(rules.slice(pos, end)))
    start = end + 1
    return <p key={i} data-item={line.startsWith('•') || line.startsWith('[subroutine]') || undefined}>{content}</p>
  })
}
