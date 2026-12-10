import { useLanguage } from '../i18n/language.tsx'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Glyph } from '../icons.tsx'
import { Details, Modal } from '../shared.tsx'
import { cards } from '../../catalog.ts'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { identityMatch } from './identityMatch.ts'
import { identityUse, Quantity, restriction, type CardActions, type CardSelection } from './cards.tsx'

export function CardBrowser({ selection, actions, counts, close }: {
  selection: CardSelection; actions: CardActions; counts: Record<string, number>; close: () => void
}) {
  // Keep the order from when the player opened the card. Removing the last
  // copy from a deck or filtered search must still let them put it back.
  const { t, card: localize } = useLanguage()
  const { list } = selection
  const browser = useRef<HTMLDivElement>(null)
  const [index, setIndex] = useState(() => list.indexOf(selection.card))
  const step = useCallback((n: number) => setIndex(i => (i + n + list.length) % list.length), [list])
  const card = list[index]
  const blocked = restriction(actions.deck, card, t)
  const identity = cards[actions.deck.identity]
  const why = !blocked && identityUse(identity, localize(identity).title, identityMatch(identity.id, card), t)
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

  return <Modal close={close} wide label={localize(card).title}>
    <div className="ws-browser" ref={browser}>
      <header>
        {list.length > 1 && <div className="ws-browse">
          <button aria-label={t('Previous card')} title={t('Previous card') + ' (←)'} onClick={() => step(-1)}><Glyph name="previous" /></button>
          <span role="status" aria-atomic="true"><span>{localize(card).title} · </span>{index + 1} / {list.length}</span>
          <button aria-label={t('Next card')} title={t('Next card') + ' (→)'} onClick={() => step(1)}><Glyph name="chevron" /></button>
        </div>}
        <div className="ws-detail">
          {blocked && <span className="ws-warning">{blocked}</span>}
          <Quantity {...actions} card={card} count={counts[card.id] ?? 0} />
        </div>
      </header>
      <div className="ws-reading" key={card.id}>
        <Details card={card}>
          {why && <details className="ws-identity-rule rulesText">
            <summary>{why}</summary>
            <PrintedRules id={identity.id} rules={identity.text} />
            {identity.faces.map((face, i) => <PrintedRules key={i} id={identity.id} face={i + 1} rules={face.text} />)}
          </details>}
        </Details>
      </div>
    </div>
  </Modal>
}
