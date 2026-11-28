import { useMemo, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { cards, fixedList, deckStats, validate, type Deck } from '../catalog.ts'
import { library, sparring } from '../lists.ts'
import type { RoomInfo } from '../protocol.ts'
import { DeckCatalog } from './deckCatalog.tsx'
import { useDeckDraft } from './deckDraft.ts'
import { InspectDeck, type Library } from './deckPicker.tsx'
import { parseList, exportList } from './deckText.ts'
import { defaultFormat, WorkshopFormat } from './formatRules.tsx'
import { Glyph } from './icons.tsx'
import { Modal, Details, identityName } from './shared.tsx'
import { Budget } from './workshop/budget.tsx'
import { byTitle, CardRow, factionName, prettify, Quantity, restriction } from './workshop/cards.tsx'
import { ChangeDeck, DeckActions, type DeckChange, type ManageDeck } from './workshop/DeckActions.tsx'
import { DeckSetup } from './workshop/DeckSetup.tsx'
import { LibraryPicker } from './workshop/LibraryPicker.tsx'

function DeckTextModal({ deck, load, close }: { deck: Deck; load: (d: Deck) => void; close: () => void }) {
  const [listText, editText] = useState(() => exportList(deck))
  const [parseError, setError] = useState('')
  return (
    <Modal close={close}>
      <h2>Decklist</h2>
      <p>
        Copy this list, or paste a plain text list with an identity and quantities. Loading replaces the
        current draft. Saved decks are preserved.
      </p>
      <textarea
        autoFocus
        onFocus={(e) => e.target.select()}
        value={listText}
        onChange={(e) => editText(e.target.value)}
        aria-label="Decklist"
      />
      <p role="alert">{parseError}</p>
      <button
        className="primary"
        onClick={() => {
          try {
            const list = parseList(listText, deck.format)
            if (fixedList(list.format) && validate(list).length) list.format = defaultFormat
            load(list)
          } catch (e) {
            setError(String(e))
          }
        }}
      >
        Load draft
      </button>
    </Modal>
  )
}

export function Editor({ all, put, play, room }: {
  all: Library
  put: (k: string, d?: Deck) => void
  play: (k: string) => void
  room?: RoomInfo
}) {
  const draft = useDeckDraft(all, put)
  const { deck, key, dirty, conflict, edit, setCount } = draft
  const [info, inspect] = useState('')
  const [dialog, open] = useState('')
  const [pending, confirm] = useState<string | Deck>()
  const [change, setChange] = useState<DeckChange>()
  const [feedback, notify] = useState<{ message: string; id?: string }>()
  const [session, reset] = useState(0)
  const [pane, setPane] = useState<'deck' | 'catalog'>('deck')
  const search = useRef<HTMLInputElement>(null)
  const identity = cards[deck.identity]
  const errors = useMemo(() => validate(deck), [deck])
  const groups = useMemo(() => {
    const entries = Object.keys(deck.cards).map(id => cards[id]).sort(byTitle)
    return [...new Set(entries.map(c => c.type))].sort().map(type => {
      const group = entries.filter(c => c.type === type)
      return { type, group, count: group.reduce((sum, c) => sum + deck.cards[c.id], 0) }
    })
  }, [deck.cards])
  const actions = { deck, setCount, inspect, choose: (identity: string) => edit({ identity }) }
  const close = () => { open(''); notify(undefined) }
  const manage: ManageDeck = (action, id) => {
    if (all[id]) setChange({ action, id, saved: all[id], draft: dialog === 'library' ? undefined : deck })
  }
  function applyChange({ action, id, saved, draft: active }: DeckChange, name: string) {
    if (action === 'Delete') {
      draft.deleteDeck(id)
      if (key === id && !dirty) reset(session + 1)
      if (!active) notify({ message: 'Deleted ' + saved.name })
    } else if (action === 'Rename') {
      draft.rename(id, name)
      if (!active) notify({ message: 'Renamed to ' + name, id })
    } else {
      const next = draft.duplicate(active ?? saved, name, !!active)
      if (!active) notify({ message: 'Created ' + name, id: next })
    }
    setChange(undefined)
  }
  const catalog = () => setPane('catalog')
  const copy = conflict || !!library[key]
  const saveLabel = copy ? 'Save copy' : !dirty ? 'Saved' : errors.length ? 'Save draft' : 'Save'
  function replace(next: string | Deck) {
    confirm(undefined)
    if (typeof next === 'string') draft.load(next)
    else draft.start(next)
    reset(session + 1)
    setPane('deck')
  }
  function load(next: string | Deck) {
    close()
    if (dirty) confirm(next)
    else replace(next)
  }

  return <section className={'editor page ' + deck.side} data-pane={pane}>
    <div className="workshop-nav segments" role="group" aria-label="Deck workshop">
      <button aria-pressed={pane === 'deck'} onClick={() => setPane('deck')}>
        <Glyph name="deck" /> My deck · {deckStats(deck).size}
      </button>
      <button aria-pressed={pane === 'catalog'} onClick={catalog}><Glyph name="search" /> Catalog</button>
    </div>
    <article key={'deck' + session} className="panel myDeck" aria-label="My deck">
      <div className="ws-links">
        <button aria-label="Decks" onClick={() => open('library')}><Glyph name="deck" /> Decks</button>
        <button aria-label="New deck" onClick={() => open('new')}><Glyph name="plus" /> New</button>
        <button className="bare" onClick={() => open('text')}>Import / Export</button>
      </div>
      <div className="ws-hero">
        <button className="ws-id" data-preview={identity.art} aria-label={'Inspect ' + identity.title}
          onClick={() => inspect(identity.id)}><img src={identity.art} alt="" /></button>
        <div>
          <span>{prettify(deck.side)} · {factionName(identity.faction)}</span>
          <div className="ws-name-line">
            <button className="ws-name bare" aria-label="Edit deck" title="Edit name, identity or format"
              onClick={() => open('edit')}><strong>{deck.name || 'Untitled deck'}</strong><Glyph name="edit" /></button>
            {!copy && all[key] && <DeckActions id={key} name={deck.name} manage={manage} />}
          </div>
          <button className="bare ws-switch-id" aria-label="Change identity" aria-haspopup="dialog"
            data-invalid={!!restriction(deck, identity) || undefined} onClick={() => open('edit')}>
            <Glyph name="swap" />
            {restriction(deck, identity) ? 'Change ineligible identity'
              : deck.name === identityName(identity.title) ? 'Change identity' : identityName(identity.title)}
          </button>
          <div className="ws-format">
            <WorkshopFormat format={deck.format} onChange={format => edit({ format })} />
            {sparring[key] && !dirty && <InspectDeck id={key} deck={deck} compact />}
          </div>
        </div>
      </div>
      {fixedList(deck.format) && <p>Preset list. Change format to customize it.</p>}
      {conflict && <p role="status">This deck {all[key] ? 'changed' : 'was deleted'} elsewhere. Save or Test will keep your draft as a new copy.</p>}
      {!groups.length && <div className="ws-empty">
        <p>Choose cards for {identityName(identity.title)}. Use <Glyph name="plus" /> to add a copy.</p>
        <button onClick={() => { catalog(); requestAnimationFrame(() => search.current?.focus()) }}>
          <Glyph name="search" /> Find cards
        </button>
      </div>}
      {groups.map(({ type, group, count }) => <section className="ws-group" key={type}>
        <h3>{prettify(type)}<span>{count}</span></h3>
        {group.map(card => <CardRow key={card.id} card={card} actions={actions} compact />)}
      </section>)}
    </article>
    <footer className="workshop-save">
      <Budget deck={deck} errors={errors} />
      <div className="row">
        <button className="primary" disabled={!dirty && !copy} onClick={() => draft.commit()}>{saveLabel}</button>
        <button disabled={!!errors.length} title={errors.length ? 'Resolve deck issues to play' : 'Test in Skirmish'}
          onClick={() => {
            // Persist the new draft key before navigation unmounts the workshop.
            play(dirty ? flushSync(() => draft.commit()) : key)
          }}><Glyph name="play" /> Test</button>
      </div>
    </footer>
    <DeckCatalog key={session} actions={actions} input={search} focus={catalog} />
    {dialog === 'library' && <LibraryPicker all={all} selected={key} load={load}
      manage={manage} feedback={feedback} close={close} />}
    {change && <ChangeDeck change={change} all={all} dirty={change.id === key && dirty}
      apply={name => applyChange(change, name)} close={() => setChange(undefined)} />}
    {dialog === 'text' && <DeckTextModal deck={deck} load={load} close={close} />}
    {dialog === 'new' && <DeckSetup room={room} apply={load} close={close} />}
    {dialog === 'edit' && <DeckSetup deck={deck} apply={next => { edit(next); close() }} close={close} />}
    {typeof pending === 'string' && !all[pending] ? <Modal close={() => confirm(undefined)} label="Deck unavailable">
      <h2>Deck unavailable</h2>
      <p>That deck was deleted elsewhere. Your current draft is unchanged.</p>
      <button onClick={() => { confirm(undefined); open('library') }}>Choose another deck</button>
    </Modal> : pending && <Modal close={() => confirm(undefined)} label="Unsaved changes">
      <h2>Save changes?</h2>
      <p>Switching decks will replace your draft of {deck.name}.</p>
      <div className="row wrap">
        <button className="primary" onClick={() => { draft.commit(); replace(pending) }}>{saveLabel} &amp; switch</button>
        <button onClick={() => replace(pending)}>Discard changes</button>
        <button onClick={() => confirm(undefined)}>Keep editing</button>
      </div>
    </Modal>}
    {info && <Modal close={() => inspect('')} wide label={cards[info].title}>
      <Details card={cards[info]}>
        <div className="ws-detail">
          <Quantity {...actions} card={cards[info]} />
          <span className="ws-warning">{restriction(deck, cards[info])}</span>
        </div>
      </Details>
    </Modal>}
  </section>
}
