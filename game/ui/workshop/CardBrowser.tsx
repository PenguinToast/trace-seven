import { useCallback, useEffect, useRef, useState } from 'react'
import { Glyph } from '../icons.tsx'
import { Details, Modal } from '../shared.tsx'
import { Quantity, restriction, type CardActions, type CardSelection } from './cards.tsx'

export function CardBrowser({ selection, actions, counts, close }: {
  selection: CardSelection; actions: CardActions; counts: Record<string, number>; close: () => void
}) {
  // Keep the order from when the player opened the card. Removing the last
  // copy from a deck or filtered search must still let them put it back.
  const { list } = selection
  const browser = useRef<HTMLDivElement>(null)
  const [index, setIndex] = useState(() => list.indexOf(selection.card))
  const step = useCallback((n: number) => setIndex(i => (i + n + list.length) % list.length), [list])
  const card = list[index]
  const blocked = restriction(actions.deck, card)
  useEffect(() => {
    if (list.length < 2) return
    const dialog = browser.current!.closest('dialog')!
    function key(e: KeyboardEvent) {
      if (e.defaultPrevented || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey ||
          (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') ||
          !(e.target instanceof Element) || e.target.closest('dialog') !== dialog) return
      e.preventDefault()
      step(e.key === 'ArrowRight' ? 1 : -1)
    }
    dialog.addEventListener('keydown', key)
    return () => dialog.removeEventListener('keydown', key)
  }, [list, step])

  return <Modal close={close} wide label={card.title}>
    <div className="ws-browser" ref={browser}>
      <header>
        {list.length > 1 && <div className="ws-browse">
          <button aria-label="Previous card" title="Previous card (←)" onClick={() => step(-1)}><Glyph name="previous" /></button>
          <span role="status" aria-atomic="true"><span>{card.title} · </span>{index + 1} / {list.length}</span>
          <button aria-label="Next card" title="Next card (→)" onClick={() => step(1)}><Glyph name="chevron" /></button>
        </div>}
        <div className="ws-detail">
          {blocked && <span className="ws-warning">{blocked}</span>}
          <Quantity {...actions} card={card} count={counts[card.id] ?? 0} />
        </div>
      </header>
      <div className="ws-reading" key={card.id}>
        <Details card={card} />
      </div>
    </div>
  </Modal>
}
