import type { StartSolo } from './navigation.ts'
import { library, skirmishOpponents, sparring } from '../lists.ts'
import { parseList, exportList } from './deckText.ts'
import { useLayoutEffect, useRef, useState } from 'react'
import { cards, formats, fixedList, deckStats, validate, cardLegality, type Deck } from '../catalog.ts'
import { supported } from '../registry.ts'
import type { Side } from '../types.ts'
import { sides, rival, difficulty } from '../protocol.ts'
import { sameJson as same, useStored, uid } from './storage.ts'
import { Icon, Modal, Details } from './shared.tsx'
import { DeckOptions, InspectDeck, Selector, SparringSeat, type Library } from './deckPicker.tsx'
import { FormatRules, LegalityBadge } from './formatRules.tsx'
export { DeckList, Selector, type Library } from './deckPicker.tsx'

export function Level({
  value,
  change,
  caption = 'Opponent skill',
}: {
  value: number
  change: (n: number) => void
  caption?: string
}) {
  return (
    <label>
      {caption}
      <select value={value} onChange={(e) => change(+e.target.value)}>
        {difficulty.map((t, i) => (
          <option key={i} value={i}>
            {t} · {['Easy', 'Medium', 'Hard'][i]}
          </option>
        ))}
      </select>
    </label>
  )
}
export const filterDecks = (lists: Library, side: Side, test: (d: Deck) => boolean = () => true) =>
  Object.fromEntries(Object.entries(lists).filter(([, d]) => d.side === side && test(d)))
export function Practice({ all, solo, initial }: { all: Library; solo: StartSolo; initial: string }) {
  const [key, set] = useState(all[initial] && !validate(all[initial]).length ? initial : 'starter-runner')
  const [enemy, pick] = useState(''),
    [level, change] = useState(1),
    [spar, setSpar] = useState(!!sparring[key])
  const deck = all[key],
    side = deck.side
  const bots = skirmishOpponents(all, deck)
  const first = (s: Side) => Object.keys(sparring).find((k) => sparring[k].side === s)!
  const against = bots[enemy]
    ? enemy
    : sparring[key]
    ? first(rival(side))
    : Object.keys(bots).find((k) => bots[k].format === deck.format) ?? Object.keys(bots)[0]
  return (
    <section className="practice sheet">
      <header className="row">
        <div>
          <small>Single player</small>
          <h1>Skirmish</h1>
        </div>
        <div className="segments" role="group" aria-label="Your side">
          {sides.map((s) => (
            <button
              key={s}
              className={s}
              aria-pressed={side === s}
              onClick={() => {
                if (s === side) return
                pick(key)
                set(against)
              }}
            >
              <Icon name={s} />
              {s}
            </button>
          ))}
        </div>
      </header>
      <div className="deck-modes" role="group" aria-label="Deck selection">
        <button aria-pressed={!spar} onClick={() => setSpar(false)}>
          All decks
        </button>
        <button
          aria-pressed={spar}
          onClick={() => {
            if (!sparring[key]) set(first(side))
            pick(sparring[against] ? against : first(rival(side)))
            setSpar(true)
          }}
        >
          Faction sparring
        </button>
      </div>
      {spar ? (
        <div className="duel sparring">
          <SparringSeat id={key} select={set} />
          <SparringSeat id={against} select={pick} opponent />
        </div>
      ) : (
        <div className="duel skirmish">
          {[deck, bots[against]].map((d, i) => (
            <article key={d.side} className={d.side}>
              <img
                src={cards[d.identity].art}
                alt={cards[d.identity].title}
                data-preview={cards[d.identity].art}
              />
              <div>
                <small>{formats[d.format]}</small>
                <h3>{cards[d.identity].title.split(':')[0]}</h3>
              </div>
              <Selector
                lists={i ? bots : filterDecks(all, side)}
                deck={i ? against : key}
                select={i ? pick : set}
                caption={i ? 'AI opponent' : 'Your deck'}
                showIdentity={false}
              />
              {d.plan && <p>{d.plan}</p>}
            </article>
          ))}
        </div>
      )}
      {spar && (
        <p>Play to 7 agenda points. These Core Sets decks are legal in Startup and Standard. Customize a copy in the Deck workshop.</p>
      )}
      {fixedList(deck.format) && (
        <p>Teaching decks come in pairs. Try Faction sparring to learn each faction in a full match.</p>
      )}
      <div className="row practice-start">
        <Level value={level} change={change} />
        <button
          className="primary"
          onClick={() =>
            solo({ deck, enemy: bots[against] === library[against] ? against : bots[against], side, level })
          }
        >
          Start match <Icon name="arrow" />
        </button>
      </div>
    </section>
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
  const [draft, setDraft] = useStored<{ key: string; d: Deck; base?: Deck }>('draft', {
    key: 'spar-anarch',
    d: all['spar-anarch'],
    base: all['spar-anarch'],
  })
  const { key } = draft
  const d = draft.base && all[key] && same(draft.base, draft.d) ? all[key] : draft.d
  const changed = draft.base && !same(d, all[key]) && !same(draft.base, all[key])
  const [listText, editText] = useState<string>(),
    [parseError, setError] = useState('')
  const set = (patch: Partial<Deck>) =>
    setDraft({ key, base: changed ? draft.base : all[key], d: { ...d, ...patch, plan: undefined } })
  const [info, pick] = useState(''),
    [search, find] = useState(''),
    [catalog, show] = useState(false),
    [type, filter] = useState(''),
    [saved, note] = useState(''),
    [pane, setPane] = useState<'deck' | 'catalog'>('deck'),
    [issues, showIssues] = useState(false)
  const gallery = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (gallery.current) gallery.current.scrollTop = 0
  }, [search, catalog, type, d.format, d.side])
  const alter = (k: string, n: number) => {
    const list = { ...d.cards, [k]: n }
    if (n < 1) delete list[k]
    set({ cards: list })
  }
  const isFixed = fixedList(d.format),
    pool = Object.values(cards)
  const playable = pool.filter(
    (c) =>
      c.side === d.side &&
      supported.has(c.id) &&
      (isFixed ? c.id === d.identity || c.id in d.cards : cardLegality(c, d.format) === 'legal'),
  )
  // A named search can explain a ban even while browsing the legal pool.
  const query = search.toLowerCase().trim()
  const namedBans =
    !catalog && query && !isFixed
      ? pool.filter(
          (c) =>
            c.side === d.side &&
            c.title.toLowerCase().includes(query) &&
            cardLegality(c, d.format) === 'banned',
        )
      : []
  const selected = (catalog ? pool : [...playable, ...namedBans]).filter(
    (c) =>
      (!type || type === c.type) &&
      [c.title, c.faction, c.set, c.text, ...c.subtypes].join(' ').toLowerCase().includes(query),
  )
  const errors = validate(d),
    stats = deckStats(d)
  const commit = (copy = false) => {
    if (changed) copy = true
    const id = copy || library[key] || key === 'imported' ? uid() : key
    const value = copy || (library[key] && library[key].name === d.name) ? { ...d, name: d.name + ' +' } : d
    save(id, value)
    setDraft({ key: id, d: value, base: value })
    note('Saved')
    setTimeout(() => note(''), 1700)
    return id
  }
  return (
    <section className="editor page" data-pane={pane}>
      <div className="workshop-nav segments" role="group" aria-label="Deck workshop">
        <button aria-pressed={pane === 'deck'} onClick={() => setPane('deck')}>
          My deck · {stats.size}
          {!!errors.length && <span aria-label="Deck needs edits">!</span>}
        </button>
        <button aria-pressed={pane === 'catalog'} onClick={() => setPane('catalog')}>Catalog</button>
      </div>
      <article className="panel myDeck" aria-label="My deck" onFocusCapture={() => setPane('deck')}>
        <div className="row workshop-heading">
          <h2>Deck workshop</h2>
          <button
            className="bare"
            onClick={() => {
              editText(exportList(d))
              setError('')
            }}
          >
            Import / Export
          </button>
        </div>
        {listText !== undefined && (
          <Modal close={() => editText(undefined)}>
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
                  const imported = parseList(listText, d.format)
                  setDraft({ key: 'imported', d: imported })
                  editText(undefined)
                  filter('')
                } catch (e) {
                  setError(String(e))
                }
              }}
            >
              Load draft
            </button>
          </Modal>
        )}
        <select
          aria-label="Load deck"
          value={key}
          onChange={(e) => {
            setDraft({ key: e.target.value, d: all[e.target.value], base: all[e.target.value] })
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
        {sparring[key] && d === all[key] && <InspectDeck id={key} deck={d} />}
        <label>
          Name
          <input value={d.name} onChange={(e) => set({ name: e.target.value })} />
        </label>
        <select aria-label="Format" value={d.format} onChange={(e) => set({ format: e.target.value })}>
          {Object.entries(formats)
            .filter(([k]) => k === d.format || !fixedList(k))
            .map(([k, n]) => (
              <option key={k} value={k}>
                {n}
              </option>
            ))}
        </select>
        <FormatRules format={d.format} />
        <select aria-label="Identity" value={d.identity} onChange={(e) => set({ identity: e.target.value })}>
          {[cards[d.identity], ...playable.filter((c) => c.type === 'identity' && c.id !== d.identity)].map(
            (c) => (
              <option key={c.id} value={c.id}>
                {c.title}
              </option>
            ),
          )}
        </select>
        {changed && (
          <p role="status">This deck changed elsewhere. Save or Test will keep your draft as a new copy.</p>
        )}
        <div className="list">
          {Object.entries(d.cards)
            .sort(([a], [b]) => cards[a].type.localeCompare(cards[b].type))
            .map(([k, n]) => (
              <div className="row" key={k}>
                <button data-preview={cards[k].art} onClick={() => pick(k)}>
                  <b>{n}</b>
                  <span>
                    {cards[k].title}
                    <LegalityBadge card={cards[k]} format={d.format} />
                  </span>
                </button>
                {!isFixed && (
                  <>
                    <button aria-label={'Remove ' + cards[k].title} onClick={() => alter(k, n - 1)}>
                      −
                    </button>
                    <button
                      disabled={!playable.includes(cards[k])}
                      aria-label={'Add ' + cards[k].title}
                      onClick={() => alter(k, n + 1)}
                    >
                      +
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
          {d.side === 'corp' && ' · ' + stats.points + ' points'}
        </p>
        {errors.length ? (
          <button className="workshop-issue" aria-haspopup="dialog" onClick={() => showIssues(true)}>
            <span>{errors[0]}</span>
            <b>{errors.length > 1 ? '+' + (errors.length - 1) : '↗'}</b>
          </button>
        ) : (
          <div className="row">
            <button className="primary" onClick={() => commit()}>
              {changed || library[key] ? 'Save copy' : saved || 'Save'}
            </button>
            {!library[key] && !changed && (
              <button onClick={() => commit(true)}>
                Copy
              </button>
            )}
            <button onClick={() => play(d === all[key] ? key : commit())}>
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
      <article className="panel collection" aria-label="Catalog" onFocusCapture={() => setPane('catalog')}>
        <div className="collectionFilters">
          <div className="row">
            <input
              placeholder="Find cards"
              aria-label="Search name, faction, subtype or text"
              type="search"
              value={search}
              onChange={(e) => find(e.target.value)}
            />
            <select aria-label="Type" value={type} onChange={(e) => filter(e.target.value)}>
              <option value="">All types</option>
              {[...new Set(pool.map((c) => c.type))].map((t) => (
                <option key={t}>{t}</option>
              ))}
            </select>
          </div>
          <label>
            <input type="checkbox" checked={catalog} onChange={(e) => show(e.target.checked)} />
            Show all sets and banned cards
          </label>
        </div>
        <div ref={gallery} className="gallery">
          {!selected.length && <p>No matching cards.</p>}
          {selected.map((c) => (
            <div key={c.id}>
              <button className="bare" data-preview={c.art} onClick={() => pick(c.id)}>
                <img loading="lazy" src={c.art} alt={c.title} />
                <span aria-hidden="true">{c.title}</span>
              </button>
              <LegalityBadge card={c} format={d.format} />
              {!supported.has(c.id) ? (
                <small>Catalog only</small>
              ) : (
                !isFixed &&
                playable.includes(c) &&
                c.type !== 'identity' && (
                  <button
                    aria-label={'Add ' + c.title}
                    onClick={() => alter(c.id, (d.cards[c.id] || 0) + 1)}
                  >
                    + Add {d.cards[c.id] ? ' · ' + d.cards[c.id] : ''}
                  </button>
                )
              )}
            </div>
          ))}
        </div>
      </article>
      {info && (
        <Modal close={() => pick('')} wide>
          <Details card={cards[info]}>
            <LegalityBadge card={cards[info]} format={d.format} />
          </Details>
        </Modal>
      )}
    </section>
  )
}
