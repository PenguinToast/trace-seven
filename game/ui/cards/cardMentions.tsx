import { cards } from '../../catalog.ts'

// Match full titles only among the cards in this guide or puzzle.
export function cardMentions(ids: string[], pick: (id: string) => void) {
  const byTitle = new Map(ids.map((id) => [cards[id].title, cards[id]]))
  const names = [...byTitle.keys()]
    .sort((a, b) => b.length - a.length)
    .map((name) => name.replace(/[.*+?^$(){}|[\]\\]/g, '\\$&'))
  const pattern = new RegExp('(?<!\\p{L})(' + names.join('|') + ')(?!\\p{L})', 'u')
  return (text: string) => text.split(pattern).map((part, i) => {
    const c = byTitle.get(part)
    return c ? (
      <button key={i} className="card-mention" aria-label={'Inspect ' + c.title} aria-haspopup="dialog" data-preview={c.art} onClick={() => pick(c.id)}>
        {c.title}
      </button>
    ) : (
      part
    )
  })
}
