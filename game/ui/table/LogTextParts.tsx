import { Fragment, memo, type ReactNode } from 'react'
import { cardLabel } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { MessagePart } from '../i18n/log.ts'
import { InlineSymbol } from '../richText.tsx'
import { symbolParts, type GameSymbol } from '../symbols.ts'
import { displayKeywords, statText } from './keywordText.tsx'
import { definitionText, glossaryEntry, symbolTerm, type Term } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'

type Amount = Pick<GameSymbol, 'icon' | 'unit' | 'amount'> & { repeat?: number }

// Each amount gets its own target, even when a price repeats the same
// unit for the base, payment and several individual adjustments.
export function LogAmount({ words, prefix, ...symbol }: Amount & { words: string; prefix?: boolean }) {
  const language = useLanguage()
  const term = symbolTerm(symbol)
  if (!term) return <InlineSymbol {...symbol} words={words} />
  return <Readout className={'lessonTerm logAmount' + (prefix ? ' eventClickCost' : '')}
    aria-label={words} label={term.label} heading={prefix ? words : undefined} icon={symbol.icon}
    help={<>{definitionText(term, language)}</>}>
    <InlineSymbol {...symbol} />
  </Readout>
}

type Props = {
  parts: MessagePart[]
  source: string
  link?: (part: MessagePart) => ReactNode
}

// Card references and server IDs are authoritative. Only search the
// surrounding prose for keywords, using the original to resolve translations.
export const LogText = memo(function LogText({ parts, source, link }: Props) {
  const language = useLanguage()
  const seen = new Set<Term>()
  function content(part: MessagePart) {
    // The compact recap replaces the latest message in place. A plain
    // title needs its own element just as a clickable card does.
    if (part.id) return link ? link(part) : <span>{cardLabel(language.title({ id: part.id, face: part.face }))}</span>
    if (part.server) return statText(part.text, glossaryEntry(part.server)?.label ?? 'Remote server')
    if (part.symbol) return <LogAmount {...part.symbol} words={part.text} />
    // Signed payments and older prices can contain printed symbols.
    return (symbolParts(part.text) ?? [part.text]).map((piece, i) =>
      typeof piece === 'string'
        ? <Fragment key={i}>{displayKeywords(piece, seen, language, source)}</Fragment>
        : <LogAmount key={i} {...piece} words={language.symbol(piece)} />)
  }
  return parts.map((part, i) => part.kind === 'text' || part.kind === 'card'
    ? <Fragment key={i}>{content(part)}</Fragment>
    : <span key={i} data-type={part.kind}>{content(part)}</span>)
})

export function LogProse({ text, source = text }: { text: string; source?: string }) {
  return <LogText parts={[{ kind: 'text', text }]} source={source} />
}
