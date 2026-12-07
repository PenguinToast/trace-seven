import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { symbolParts, type GameSymbol } from './symbols.ts'

// Keep the amount and its unit together and expose one spoken label. A
// single wrapper keeps inline text together inside flex layouts like buttons.
export function richText(s: string) {
  const parts = symbolParts(s)
  return parts ? <Symbols parts={parts} /> : s
}

function Symbols({ parts }: { parts: (string | GameSymbol)[] }) {
  const { symbol } = useLanguage()
  return <span>{parts.map((part, i) => {
    if (typeof part === 'string') return part
    const words = symbol(part)
    return <span className="rulesSymbol" role="img" aria-label={words} title={words} key={i}>
      {part.amount}{part.icon === 'credits' ? '₡' :
        Array.from({ length: part.repeat }, (_, k) => <Glyph name={part.icon} key={k} />)}
    </span>
  })}</span>
}
