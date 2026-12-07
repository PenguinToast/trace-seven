import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { cards } from '../../catalog.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { Details, Modal } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { remainingCards } from './deckInventory.ts'
import type { BoardControls } from './useTableControls.ts'
import './deckInventory.css'

const headings: Record<string, string> = {
  agenda: 'Agendas', asset: 'Assets', ice: 'Ice', operation: 'Operations', upgrade: 'Upgrades',
  event: 'Events', hardware: 'Hardware', program: 'Programs', resource: 'Resources',
}

function Inventory({ counts }: { counts: Record<string, number> }) {
  const { card, locale, t } = useLanguage()
  const [detail, setDetail] = useState<string>()
  // Even a scripted puzzle's starting list can be in draw order.
  const ids = Object.keys(counts).sort((a, b) => card(cards[a]).title.localeCompare(card(cards[b]).title, locale))
  return <>
    <div className="inventoryGroups">
      {Object.entries(headings).map(([type, heading]) => {
        const group = ids.filter(id => cards[id].type === type)
        if (!group.length) return null
        return <section key={type}>
          <h3>{locale === 'en' ? heading : t(type)} <span>{group.reduce((sum, id) => sum + counts[id], 0)}</span></h3>
          {group.map(id => <button key={id} className="bare" data-preview={cards[id].art}
            aria-haspopup="dialog" onClick={() => setDetail(id)}>
            <b>{counts[id]}×</b>{card(cards[id]).title}
          </button>)}
        </section>
      })}
    </div>
    {detail && <Modal label={card(cards[detail]).title} wide close={() => setDetail(undefined)}>
      <Details card={cards[detail]} />
    </Modal>}
  </>
}

export function DeckInspector({ side, snap, controls }: {
  side: Side
  snap: Snapshot
  controls: BoardControls
}) {
  const { t: tr } = useLanguage()
  const { v, open, inspect } = controls
  const name = side === 'corp' ? 'R&D' : 'Stack'
  const size = v[side].deck
  // A shared replay can change perspective. The snapshot list always
  // belongs to the original seat, regardless of the displayed board.
  const own = snap.perspective !== 'public' && side === snap.brief.side && side === v.side
  const counts = own ? remainingCards(v, side, snap.decklist) : undefined
  const rd = side === 'corp' && v.servers.find(s => s.id === 'rd')
  const installed = rd ? [...rd.root, ...rd.ice] : []
  const close = () => open('')
  return <Modal label={name} wide={!!counts && Object.keys(counts).length > 7} close={close}>
    <div className={!own && size > 0 ? 'privateDeck ' + side : undefined}>
      {!own && size > 0 && <Sleeve side={side} back={snap.cardBacks?.[side]} />}
      <div>
        <h2 className="inventoryHeading">{name}
          <span>{size} {size === 1 ? tr('card') : tr('cards')} {tr('left')}</span>
        </h2>
        <div className="inventorySummary">
          {size > 0 && <p>{counts ? tr('From the decklist · Draw order hidden')
            : own ? tr('The visible cards don’t account for the whole deck here.')
            : tr('Only the owner can see which cards remain.')}</p>}
          {installed.length > 0 && <button className="bare" aria-haspopup="dialog" onClick={() => {
            close()
            inspect({ title: 'Installed at R&D', faces: installed })
          }}>{tr('Inspect ice & root ·')} {installed.length} <Glyph name="launch" /></button>}
        </div>
      </div>
    </div>
    {size > 0 && counts && <Inventory counts={counts} />}
  </Modal>
}
