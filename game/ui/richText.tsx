import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { symbolParts, type GameSymbol } from './symbols.ts'

export function InlineSymbol({ amount, icon, repeat = 1, words }: Pick<GameSymbol, 'amount' | 'icon'> & { repeat?: number; words?: string }) {
  return <span className="rulesSymbol" role={words ? 'img' : undefined} aria-label={words} title={words}>
    {icon === 'credits' ? amount + '₡' : <>
      {amount && <span>{amount}</span>}
      {Array.from({ length: repeat }, (_, k) => <Glyph name={icon} key={k} />)}
    </>}
  </span>
}

// Keep the amount and its unit together and expose one spoken label. A
// single wrapper keeps inline text together inside flex layouts like buttons.
export function richText(s: string) {
  const parts = symbolParts(s)
  return parts ? <Symbols parts={parts} /> : s
}

function Symbols({ parts }: { parts: (string | GameSymbol)[] }) {
  const { symbol } = useLanguage()
  return <span>{parts.map((part, i) => {
    if (typeof part === 'string') return <span key={i}>{part}</span>
    return <InlineSymbol key={i} amount={part.amount} icon={part.icon} repeat={part.repeat} words={symbol(part)} />
  })}</span>
}
