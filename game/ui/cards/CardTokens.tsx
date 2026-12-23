import { memo, type ReactNode } from 'react'
import { keywordText } from '../table/keywordText.tsx'
import { cards } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import type { Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { definitionText, glossaryEntry } from '../table/lessonTerms.ts'
import { Readout } from '../table/Readout.tsx'
import type { CardStat } from './cardStats.ts'
import { printedGlyphs, recurringGem } from '../printedGlyphs.ts'
import { Glyph, Icon } from '../icons.tsx'

// Use the same silhouettes on the miniature and its full-text summary.
const glyphs: Record<string, string> = {
  strength: 'M12 2 21 5v6q0 7-9 11-9-4-9-11V5Z',
  power: 'M14 2 4 14h7l-1 8 10-13h-7Z',
  virus: 'M12 6 17 9v6l-5 3-5-3V9Z M12 6V2m0 16v4M7 9 3 6m14 9 4 3M7 15l-4 3M17 9l4-3',
  credit: printedGlyphs.credits,
  recurringCredit: printedGlyphs.recurringCredit,
  advancement: 'm4 12 8-8 8 8M4 20l8-8 8 8',
  agenda: 'M5 21V4h15l-4 5 4 5H5',
  badPub: 'M12 3 2 20h20ZM12 9v4m0 3v.2',
  hosted: 'M9 7h11v14H9zM15 3H4v14',
  suppressed: 'M12 2v7M5.6 6.6a9 9 0 0 0 12.7 12.7M17 5.5a9 9 0 0 1 3.5 9M2 2l20 20',
  unrezzed: 'M6 10h12v10H6zM8 10V7a4 4 0 0 1 8 0v3',
  seen: 'M3 3v6h6M3.3 9a9 9 0 1 1 0 6M12 7v5l3 2',
  facedown: 'M3 3l18 18M8 6q2-1 4-1 6 0 10 7l-3 4M16 18q-2 1-4 1-6 0-10-7l3-4M9 12a3 3 0 0 0 3 3m3-3a3 3 0 0 0-3-3',
}

const pathFor = (kind: string) => glyphs[kind] ?? 'M12 3 21 12l-9 9-9-9Z'

// Motion can outlive the badge, especially when its last counter is spent.
export function counterIcon(kind: string) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
  svg.setAttribute('viewBox', '0 0 24 24')
  if (kind === 'recurringCredit') {
    const gem = document.createElementNS(svg.namespaceURI, 'path')
    for (const [key, value] of Object.entries(recurringGem)) gem.setAttribute(key, value)
    svg.append(gem)
    svg.dataset.icon = kind
  }
  const path = document.createElementNS(svg.namespaceURI, 'path')
  path.setAttribute('d', pathFor(kind))
  svg.append(path)
  return svg
}

export function counterStamp(kind: string, text: string) {
  const el = document.createElement('span')
  el.className = 'counterStamp'
  el.dataset.stat = kind
  el.append(counterIcon(kind), text)
  return el
}

export function StatGlyph({ kind }: { kind: string }) {
  if (kind === 'points') return <Glyph name="points" />
  if (kind === 'recurringCredit') return <Icon name={kind} />
  return (
    <svg
      viewBox="0 0 24 24"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      strokeWidth={kind === 'advancement' ? 3.5 : 2.7}
      strokeLinejoin="round"
      strokeLinecap="round"
    >
      <path d={pathFor(kind)} fill={kind === 'power' ? 'currentColor' : 'none'} />
      {kind === 'virus' && <circle cx="12" cy="12" r="1.7" fill="currentColor" stroke="none" />}
    </svg>
  )
}

// A new action or destination can change a card's button without
// changing its counters. Compare only their labels, values and kinds.
export const CardTokens = memo(function CardTokens({ stats }: { stats: CardStat[] }) {
  if (!stats.length) return null
  return (
    <span className="tokens" aria-hidden="true">
      {stats.map(({ kind, count, description, stealthCredit }) => (
        <span className="token" key={kind} data-stat={kind} data-description={description}
          data-empty={count === 0 || undefined} data-stealth={stealthCredit}>
          <StatGlyph kind={kind} />
          {/* Update text in place. The circuit shows changes on the board. */}
          {count != null && <span>{count < 0 ? '−' + Math.abs(count) : count}</span>}
        </span>
      ))}
    </span>
  )
}, (a, b) => sameJSON(a.stats, b.stats))

// The engine supplies the visible causes. Older recordings only have a
// total. Never infer card abilities or hidden sources from the board.
export function StrengthReadout({ face, compact }: { face: Face; compact?: boolean }) {
  const language = useLanguage()
  const { t, translate } = language
  const value = face.strength
  if (value === undefined) return null
  const card = cards[face.id ?? '']
  const base = card?.strength
  const title = translate(msg('Strength {0}', value))
  const effects = face.strengthSources ?? []
  const rest = base == null ? 0 : value - base - effects.reduce((n, effect) => n + effect.amount, 0)
  const lines = rest ? [...effects, { amount: rest, label: msg('Other effects') }] : effects
  const shield = <StatGlyph kind="strength" />
  const help = <>
    {base != null && <span className="strengthList">
      <span>{t('Printed strength')}<b>{base}</b></span>
      {lines.map(({ amount, label }, i) => <span key={i}>
        {translate(label)}<b>{amount > 0 ? '+' : amount < 0 ? '−' : ''}{Math.abs(amount)}</b>
      </span>)}
    </span>}
    {card?.type === 'ice'
      ? translate(msg('An icebreaker needs at least {0} strength to break a subroutine.', value))
      : definitionText(glossaryEntry('Strength')!, language)}
  </>
  return <Readout className={compact ? 'bare strengthReadout' : 'lessonTerm strengthReadout'}
    localizedLabel label={title} heading={<>{shield}{title}</>} help={help} preferAbove>
    {compact ? <span className="tokenSummaryItem" data-stat="strength">{shield}{value}</span>
      : language.inline('Strength {0}', { 0: <span key="value" className="strengthValue">{value}</span> })}
  </Readout>
}

export function SummaryToken({ stat, children }: { stat: Omit<CardStat, 'count'>; children: ReactNode }) {
  return <span className="tokenSummaryItem" data-stat={stat.kind} data-stealth={stat.stealthCredit}>
    <StatGlyph kind={stat.kind} />{children}
  </span>
}

export function TokenSummary({ stats, face }: { stats: Omit<CardStat, 'count'>[]; face?: Face }) {
  if (!stats.length) return null
  return (
    <div className="tokenSummary">
      {stats.map(stat => (
        <SummaryToken key={stat.stealthCredit ? stat.kind + '/stealth' : stat.kind} stat={stat}>
          {stat.kind === 'strength' && face ? <StrengthReadout face={face} /> : <span>{keywordText(stat.description)}</span>}
        </SummaryToken>
      ))}
    </div>
  )
}
