import { cards, type Deck } from '../catalog.ts'
const plain = (s: string) => s.normalize('NFKD').replace(/\p{M}/gu, '').replace(/[’ʼ]/g, "'").toLowerCase()
const titles = Object.values(cards)
  .map((card) => ({ card, title: plain(card.title) }))
  .sort((a, b) => b.title.length - a.title.length)

export function exportList(d: Deck) {
  return [
    cards[d.identity].title,
    '',
    ...Object.entries(d.cards).map(([id, n]) => n + 'x ' + cards[id].title),
  ].join('\n')
}

// Accept plain text decklists with optional set names and influence dots.
export function parseList(text: string, format: string): Deck {
  const counts: Deck['cards'] = {}
  let identity = ''
  for (const raw of text.split('\n')) {
    const line = plain(raw.trim())
    const count = line.match(/^(\d+)(?:[x×])?\s+/)
    const name = line.slice(count?.[0].length || 0).replace(/^identity:\s*/, '')
    const entry = titles.find(
      (e) => name === e.title || (name.startsWith(e.title) && /^\s+[(•●]/.test(name.slice(e.title.length))),
    )
    if (entry?.card.type === 'identity') {
      if (identity && identity !== entry.card.id) throw Error('Use one identity.')
      identity = entry.card.id
    } else if (count && !/^\d+ (influence|cards|agenda points)\b/.test(line)) {
      if (!entry) throw Error('Unknown card · ' + raw)
      const n = (counts[entry.card.id] || 0) + Number(count[1])
      if (!Number(count[1]) || n > 99) throw Error('Check the quantity for ' + entry.card.title + '.')
      counts[entry.card.id] = n
    } else if (entry) throw Error('Add a quantity before ' + entry.card.title)
  }
  if (!identity) throw Error('Include the complete identity title.')
  return {
    identity,
    side: cards[identity].side,
    format,
    cards: counts,
    name: cards[identity].title.split(':')[0] + ' · imported',
  }
}
