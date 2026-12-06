import type { IconName } from './icons.tsx'

const symbols = {
  credit: ['credits', 'credit', 'credits'],
  'recurring-credit': ['recurringCredit', 'recurring credit', 'recurring credits'],
  click: ['click', 'click', 'clicks'],
  mu: ['memory', 'memory unit', 'memory units'],
  link: ['link', 'link'],
  subroutine: ['branch', 'subroutine'],
  interrupt: ['interrupt', 'interrupt'],
  trash: ['trash', 'trash this card'],
} as const satisfies Record<string, readonly [IconName, string, string?]>

type GameSymbol = { raw: string; unit: string; icon: IconName; amount: string; repeat: number; words: string }

// Only recognized card markup, the credit gem, and prices from older match
// histories. Leave literal brackets (e.g. card numbers) and prose intact.
const tokens = /([+−-]?\b(?:\d+|X))?(₡|\[c\]|(?:\[click\])+|\[([\w-]+)\]| cr(?![\p{L}\p{M}\p{N}_]))/gu

export function symbolParts(s: string) {
  const parts: (string | GameSymbol)[] = []
  let end = 0
  for (const match of s.matchAll(tokens)) {
    const [raw, amount = '', token, name] = match
    if ((name && !Object.hasOwn(symbols, name)) || (token === ' cr' && !amount)) continue
    const clicks = token.startsWith('[click]')
    const repeat = clicks ? token.length / '[click]'.length : 1
    const key = name || (clicks ? 'click' : 'credit')
    const [icon, unit, plural = unit] = symbols[key as keyof typeof symbols]
    const count = amount || (repeat > 1 ? String(repeat) : '')
    const words = count
      ? count + ' ' + (/^[+−-]?1$/.test(count) ? unit : plural)
      : key === 'credit' ? 'credits' : key === 'mu' ? 'memory' : unit
    if (match.index > end) parts.push(s.slice(end, match.index))
    parts.push({ raw, unit, icon, amount, repeat, words })
    end = match.index + raw.length
  }
  if (!parts.length) return
  if (end < s.length) parts.push(s.slice(end))
  return parts
}

// Use full words in native tooltips, search and accessible names.
export function text(s: string) {
  return symbolParts(s)?.map(part => typeof part === 'string' ? part : part.words).join('') ?? s
}
