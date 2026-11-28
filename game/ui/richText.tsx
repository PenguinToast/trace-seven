import { Glyph } from './icons.tsx'
import { symbolParts } from './symbols.ts'

// Keep the amount and its unit together and expose one spoken label. A
// single wrapper keeps inline text together inside flex layouts like buttons.
export function richText(s: string) {
  const parts = symbolParts(s)
  if (!parts) return s
  return <span>{parts.map((part, i) => typeof part === 'string' ? part : (
    <span className="rulesSymbol" role="img" aria-label={part.words} title={part.words} key={i}>
      {part.amount}{part.icon === 'credits' ? '₡' :
        Array.from({ length: part.repeat }, (_, k) => <Glyph name={part.icon} key={k} />)}
    </span>
  ))}</span>
}
