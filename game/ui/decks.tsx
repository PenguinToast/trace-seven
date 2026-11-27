import { useMemo, useState } from 'react'
import { cards, formats, fixedList, deckStats, validate, type Deck } from '../catalog.ts'
import { library, sparring } from '../lists.ts'
import { DeckCatalog, playableCards } from './deckCatalog.tsx'
import { useDeckDraft } from './deckDraft.ts'
import { DeckOptions, InspectDeck, type Library } from './deckPicker.tsx'
import { parseList, exportList } from './deckText.ts'
import { FormatRules, LegalityBadge } from './formatRules.tsx'
import { Glyph } from './icons.tsx'
import { Modal, Details } from './shared.tsx'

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
            load(parseList(listText, deck.format))
            close()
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

export function Editor({
  all,
  save,
  play,
}: {
  all: Library
  save: (k: string, d: Deck) => void
  play: (k: string) => void
}) {
  const draft = useDeckDraft(all, save)
  const { deck, key, conflict, edit, setCount } = draft
  const [info, inspect] = useState('')
  const [type, filter] = useState('')
  const [saved, note] = useState('')
  const [pane, setPane] = useState<'deck' | 'catalog'>('deck')
  const [issues, showIssues] = useState(false)
  const [editingText, showText] = useState(false)
  const isFixed = fixedList(deck.format)
  const playable = useMemo(() => playableCards(deck), [deck])
  const otherIdentities = [...playable].filter((c) => c.type === 'identity' && c.id !== deck.identity)
  const errors = useMemo(() => validate(deck), [deck])
  const stats = useMemo(() => deckStats(deck), [deck])

  function commit(copy = false) {
    const id = draft.commit(copy)
    note('Saved')
    setTimeout(() => note(''), 1700)
    return id
  }

  return (
    <section className="editor page" data-pane={pane}>
      <div className="workshop-nav segments" role="group" aria-label="Deck workshop">
        <button aria-pressed={pane === 'deck'} onClick={() => setPane('deck')}>
          My deck · {stats.size}
          {!!errors.length && <span role="img" aria-label="Deck needs edits"><Glyph name="badPub" /></span>}
        </button>
        <button aria-pressed={pane === 'catalog'} onClick={() => setPane('catalog')}>Catalog</button>
      </div>
      <article className="panel myDeck" aria-label="My deck" onFocusCapture={() => setPane('deck')}>
        <div className="row workshop-heading">
          <h2>Deck workshop</h2>
          <button className="bare" onClick={() => showText(true)}>
            Import / Export
          </button>
        </div>
        {editingText && (
          <DeckTextModal
            deck={deck}
            close={() => showText(false)}
            load={(imported) => {
              draft.loadImport(imported)
              filter('')
            }}
          />
        )}
        <select
          aria-label="Load deck"
          value={key}
          onChange={(e) => {
            draft.load(e.target.value)
            filter('')
          }}
        >
          {key === 'imported' && (
            <option value="imported" disabled>
              Imported draft
            </option>
          )}
          <DeckOptions lists={all} showIdentity={false} editor />
        </select>
        {sparring[key] && deck === all[key] && <InspectDeck id={key} deck={deck} />}
        <label>
          Name
          <input value={deck.name} onChange={(e) => edit({ name: e.target.value })} />
        </label>
        <select aria-label="Format" value={deck.format} onChange={(e) => edit({ format: e.target.value })}>
          {Object.entries(formats)
            .filter(([k]) => k === deck.format || !fixedList(k))
            .map(([k, n]) => (
              <option key={k} value={k}>
                {n}
              </option>
            ))}
        </select>
        <FormatRules format={deck.format} />
        <select aria-label="Identity" value={deck.identity} onChange={(e) => edit({ identity: e.target.value })}>
          {[cards[deck.identity], ...otherIdentities].map((c) => (
            <option key={c.id} value={c.id}>
              {c.title}
            </option>
          ))}
        </select>
        {conflict && (
          <p role="status">This deck changed elsewhere. Save or Test will keep your draft as a new copy.</p>
        )}
        <div className="list">
          {Object.entries(deck.cards)
            .sort(([a], [b]) => cards[a].type.localeCompare(cards[b].type))
            .map(([k, n]) => (
              <div className="row" key={k}>
                <button data-preview={cards[k].art} onClick={() => inspect(k)}>
                  <b>{n}</b>
                  <span>
                    {cards[k].title}
                    <LegalityBadge card={cards[k]} format={deck.format} />
                  </span>
                </button>
                {!isFixed && (
                  <>
                    <button aria-label={'Remove ' + cards[k].title} onClick={() => setCount(k, n - 1)}>
                      <Glyph name="minus" />
                    </button>
                    <button
                      disabled={!playable.has(cards[k])}
                      aria-label={'Add ' + cards[k].title}
                      onClick={() => setCount(k, n + 1)}
                    >
                      <Glyph name="plus" />
                    </button>
                  </>
                )}
              </div>
            ))}
        </div>
      </article>
      <footer className="workshop-save" onFocusCapture={() => setPane('deck')}>
        <p>
          {stats.size} cards · {stats.influence} / {stats.limit ?? '∞'} influence{' '}
          {deck.side === 'corp' && ' · ' + stats.points + ' points'}
        </p>
        {errors.length ? (
          <button className="workshop-issue" aria-haspopup="dialog" onClick={() => showIssues(true)}>
            <span>{errors[0]}</span>
            <b>{errors.length > 1 ? '+' + (errors.length - 1) : <Glyph name="launch" />}</b>
          </button>
        ) : (
          <div className="row">
            <button className="primary" onClick={() => commit()}>
              {conflict || library[key] ? 'Save copy' : saved || 'Save'}
            </button>
            {!library[key] && !conflict && (
              <button onClick={() => commit(true)}>
                Copy
              </button>
            )}
            <button onClick={() => play(deck === all[key] ? key : commit())}>
              Test
            </button>
          </div>
        )}
      </footer>
      {issues && (
        <Modal close={() => showIssues(false)} label="Deck needs edits">
          <h2>Deck needs edits</h2>
          <p>Fix these issues to save or test your deck.</p>
          <ul className="issues">{errors.map((e, i) => <li key={i}>{e}</li>)}</ul>
        </Modal>
      )}
      <DeckCatalog
        deck={deck}
        playable={playable}
        type={type}
        filter={filter}
        focus={() => setPane('catalog')}
        inspect={inspect}
        setCount={setCount}
      />
      {info && (
        <Modal close={() => inspect('')} wide>
          <Details card={cards[info]}>
            <LegalityBadge card={cards[info]} format={deck.format} />
          </Details>
        </Modal>
      )}
    </section>
  )
}
