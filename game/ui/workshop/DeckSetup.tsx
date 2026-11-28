import { useState } from 'react'
import { cardLegality, cards, decks, fixedList, type Deck } from '../../catalog.ts'
import { sparring } from '../../lists.ts'
import { sides, type RoomInfo } from '../../protocol.ts'
import { supported } from '../../registry.ts'
import type { Side } from '../../types.ts'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { defaultFormat, FormatSelect, LegalityBadge } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Details, identityName, Modal } from '../shared.tsx'
import { factionName } from './cards.tsx'
import './setup.css'

const identities = Object.values(cards).filter(c => c.type === 'identity' && supported.has(c.id))

function legalIdentities(side: Side, format: string) {
  return fixedList(format)
    ? [cards[decks[format + '-' + side].identity]]
    : identities.filter(c => c.side === side && cardLegality(c, format) === 'legal')
}

function firstIdentity(side: Side, format: string) {
  const preferred = sparring[side === 'runner' ? 'spar-anarch' : 'spar-hb'].identity
  const legal = legalIdentities(side, format)
  return legal.find(c => c.id === preferred) ?? legal[0]
}

export function DeckSetup({ deck, room, apply, close }: {
  deck?: Deck
  room?: RoomInfo
  apply: (deck: Deck) => void
  close: () => void
}) {
  const [name, setName] = useState(deck?.name ?? '')
  const [side, choose] = useState<Side>(deck?.side ?? room?.side ?? 'runner')
  const [format, setFormat] = useState(deck?.format ?? (room && !fixedList(room.format) ? room.format : defaultFormat))
  const [card, pick] = useState(() => (deck && cards[deck.identity]) ?? firstIdentity(side, format))
  const [detail, inspect] = useState(false)
  const title = deck ? 'Edit deck' : 'New deck'
  const fixed = fixedList(format)
  const legal = legalIdentities(side, format)
  const invalid = !legal.includes(card)
  const groups = [...new Set(legal.map(c => c.faction))].sort()
  const deckName = name.trim() || identityName(card.title)
  const unchanged = deck?.name === deckName && deck.identity === card.id && deck.format === format

  function changeFormat(next: string) {
    setFormat(next)
    // Keep the identity of an edited deck, even if it needs replacing.
    // A new deck always starts with a legal identity.
    if (fixedList(next) || (!deck && cardLegality(card, next) !== 'legal')) pick(firstIdentity(side, next))
  }
  function submit() {
    if (!unchanged) apply({ ...deck, side, format, identity: card.id, name: deckName, cards: deck?.cards ?? {} })
  }

  return (
    <Modal label={title} close={close}>
      <div className={'deckSetup ' + side}>
        <header>
          <h2>{title}</h2>
          {!deck && <div className="segments" role="group" aria-label="Deck side">
            {sides.map(s =>
              <button key={s} className={s} aria-pressed={side === s} onClick={() => {
                if (s === side) return
                choose(s)
                pick(firstIdentity(s, format))
              }}><Icon name={s} />{sideName(s)}</button>)}
          </div>}
        </header>
        <FormatSelect format={format} onChange={changeFormat} original={deck?.format} describe />
        <div className="setupPicker">
          <label>Identity
            <select value={card.id} disabled={fixed && !invalid} aria-invalid={invalid || undefined}
              onChange={e => pick(cards[e.target.value])}>
              {invalid && <option value={card.id}>{identityName(card.title)} · Ineligible</option>}
              {groups.map(f => <optgroup key={f} label={factionName(f)}>
                {legal.filter(c => c.faction === f).map(c =>
                  <option key={c.id} value={c.id}>{identityName(c.title)}</option>)}
              </optgroup>)}
            </select>
          </label>
          {invalid && <div className="identityIssue" role="status">
            <LegalityBadge card={card} format={format} /> Choose a legal identity to play.
          </div>}
          <div className="setupIdentity">
            <button aria-label={'Inspect ' + card.title} aria-haspopup="dialog"
              data-preview={card.art} onClick={() => inspect(true)}>
              <img src={card.art} alt="" />
            </button>
            <div>
              <small>{factionName(card.faction)} · {sideName(side)}</small>
              {!fixed && <div>{card.minSize}+ cards · {card.limit === null ? 'No influence limit' : card.limit + ' influence'}</div>}
              <div className="rulesText printedRules"><PrintedRules id={card.id} rules={card.text} /></div>
              {fixed && <span>Change the format to customize this preset.</span>}
            </div>
          </div>
        </div>
        <label>Name
          <input value={name} maxLength={120} placeholder={identityName(card.title)}
            onChange={e => setName(e.target.value)} onKeyDown={e => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                e.preventDefault()
                submit()
              }
            }} />
        </label>
        <button className="primary" disabled={unchanged} onClick={submit}>
          {deck ? 'Apply changes' : 'Start building'} <Glyph name={deck ? 'check' : 'arrow'} />
        </button>
      </div>
      {detail && <Modal close={() => inspect(false)} label={card.title} wide>
        <Details card={card}><LegalityBadge card={card} format={format} /></Details>
      </Modal>}
    </Modal>
  )
}
