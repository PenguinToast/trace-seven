import { readFileSync } from 'node:fs'
import { cards } from '../../catalog.ts'
import { printedEmphasis } from '../../ui/cards/printedEmphasis.ts'

// Read the checked-in source once. A reprinted design can have a new
// illustrator even if its rules are identical to the earlier edition.
function load() {
  const { data }: { data: { code: string; text?: string; illustrator?: string }[] } =
    JSON.parse(readFileSync(new URL('../../../library/raw/netrunnerdb-cards.json', import.meta.url), 'utf8'))
  return {
    emphasis: printedEmphasis(cards, data),
    illustrators: new Map(data.map(p => [p.code, p.illustrator])),
  }
}

export const { emphasis, illustrators } = load()
