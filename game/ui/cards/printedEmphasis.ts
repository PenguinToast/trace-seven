import type { Card } from '../../catalog.ts'

type Span = [start: number, length: number, style: 'strong' | 'em']
export type Emphasis = Record<string, Span[]>
type Printing = { code: string; text?: string | null }

// Only character ranges enter the browser bundle. Prefer the canonical
// rules verbatim when a printing has different wording or unknown markup.
export function printedEmphasis(cards: Record<string, Card>, printings: Printing[]) {
  const raw = new Map(printings.map(p => [p.code, p.text ?? '']))
  const fonts: Emphasis = {}
  for (const card of Object.values(cards)) {
    const sides = raw.get(card.code)?.split('\nFlip side:\n') ?? []
    for (const [index, face] of [card, ...card.faces].entries()) {
      const markup = (sides[index] ?? '').replaceAll('<li>', '\n• ').replace(/<\/?ul>|<\/li>/g, '')
      const ranges: Span[] = []
      let removed = 0
      const plain = markup.replace(/<(strong|em)>([^<>]+)<\/\1>/g, (match, tag, word, at) => {
        ranges.push([at - removed, word.length, tag])
        removed += match.length - word.length
        return word
      })
      if (ranges.length && plain === face.text) fonts[card.id + '/' + index] = ranges
    }
  }
  return fonts
}
