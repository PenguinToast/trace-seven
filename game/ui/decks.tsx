import { library, skirmishOpponents } from '../lists.ts'
import { parseList, exportList } from './deckText.ts'
import { useState } from 'react'
import { cards, formats, fixedList, deckStats, validate, type Deck } from '../catalog.ts'
import { supported } from '../registry.ts'
import type { Side } from '../types.ts'
import { sides, difficulty } from '../protocol.ts'
import { sameJson as same, useStored, uid } from './client.ts'
import { Icon, Modal, Details } from './shared.tsx'
export type Library = Record<string, Deck>
export function DeckList({ deck: d }: { deck: Deck }) {
  const [info, set] = useState('')
  return (
    <>
      <h2>{d.name}</h2>
      <p>{d.plan}</p>
      <div className="list">
        {[d.identity, ...Object.keys(d.cards)].map((k) => (
          <button key={k} data-preview={cards[k].art} onClick={() => set(k)}>
            <b>{d.cards[k] || '◈'}</b>
            {cards[k].title}
          </button>
        ))}
      </div>
      {info && (
        <Modal close={() => set('')} wide>
          <Details card={cards[info]} />
        </Modal>
      )}
    </>
  )
}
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
export function Selector({
  lists,
  deck,
  select,
  caption = 'Your deck',
  showIdentity = true,
}: {
  lists: Library
  deck: string
  select: (id: string) => void
  caption?: string
  showIdentity?: boolean
}) {
  const [open, set] = useState(false),
    d = lists[deck]
  const groups = new Map<string, [string, Deck][]>()
  for (const [k, v] of Object.entries(lists)) {
    const group = library[k] ? (fixedList(v.format) ? 'Teaching decks' : formats[v.format]) : 'Saved decks'
    if (!groups.has(group)) groups.set(group, [])
    groups.get(group)!.push([k, v])
  }
  return (
    <>
      <label>
        {caption}
        <select value={deck} onChange={(e) => select(e.target.value)}>
          {!deck && <option value="">Select a deck</option>}
          {Array.from(groups, ([group, entries]) => (
            <optgroup key={group} label={group}>
              {entries.map(([k, v]) => (
                <option key={k} value={k}>
                  {v.name}
                  {showIdentity && ' · ' + cards[v.identity]?.title.split(':')[0]}
                </option>
              ))}
            </optgroup>
          ))}
        </select>
      </label>
      {d && (
        <button className="bare" onClick={() => set(true)}>
          Inspect {deckStats(d).size} cards ↗
        </button>
      )}
      {d && open && (
        <Modal close={() => set(false)}>
          <DeckList deck={d} />
        </Modal>
      )}
    </>
  )
}
export const filterDecks = (lists: Library, side: Side, test: (d: Deck) => boolean = () => true) =>
  Object.fromEntries(Object.entries(lists).filter(([, d]) => d.side === side && test(d)))
export function Practice({ all, solo, initial }: { all: Library; solo: (v: any) => void; initial: string }) {
  const [key, set] = useState(all[initial] ? initial : 'starter-runner')
  const [enemy, pick] = useState(''),
    [level, change] = useState(1)
  const deck = all[key],
    side = deck.side
  const bots = skirmishOpponents(all, deck)
  const against = bots[enemy]
    ? enemy
    : Object.keys(bots).find((k) => bots[k].format === deck.format) ?? Object.keys(bots)[0]
  return (
    <section className="narrow sheet">
      <small>Single player</small>
      <h1>Skirmish</h1>
      <div className="segments">
        {sides.map((s) => (
          <button
            key={s}
            className={s + ' ' + (side === s ? 'active' : '')}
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
      <div className="duel skirmish">
        {[deck, bots[against]].map((d, i) => (
          <article key={d.side} className={d.side}>
            <img src={cards[d.identity].art} alt={cards[d.identity].title} data-preview={cards[d.identity].art} />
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
      {fixedList(deck.format) && (
        <p>Teaching decks come in pairs. Switch to a constructed deck to face Worlds lists or saved decks.</p>
      )}
      <div className="row">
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
    key: 'docklands',
    d: all.docklands,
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
    [saved, note] = useState('')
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
      (isFixed ? c.id === d.identity || c.id in d.cards : c.formats.includes(d.format)),
  )
  const selected = (catalog ? pool : playable).filter(
    (c) =>
      (!type || type === c.type) &&
      [c.title, c.faction, c.set, c.text, ...c.subtypes]
        .join(' ')
        .toLowerCase()
        .includes(search.toLowerCase()),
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
    <section className="editor page">
      <article className="panel">
        <div className="row">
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
          {Object.entries(all).map(([k, v]) => (
            <option key={k} value={k}>
              {v.side} · {v.name}
            </option>
          ))}
        </select>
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
        <select aria-label="Identity" value={d.identity} onChange={(e) => set({ identity: e.target.value })}>
          {[cards[d.identity], ...playable.filter((c) => c.type === 'identity' && c.id !== d.identity)].map(
            (c) => (
              <option key={c.id} value={c.id}>
                {c.title}
              </option>
            ),
          )}
        </select>
        <p>
          {stats.size} cards · {stats.influence} / {stats.limit ?? '∞'} influence{' '}
          {d.side === 'corp' && ' · ' + stats.points + ' points'}
        </p>
        <div className="issues">
          {errors.map((e, i) => (
            <div key={i}>{e}</div>
          ))}
        </div>
        {changed && (
          <p role="status">This deck changed elsewhere. Save or Test will keep your draft as a new copy.</p>
        )}
        <div className="row">
          <button className="primary" disabled={!!errors.length} onClick={() => commit()}>
            {changed ? 'Save copy' : saved || 'Save'}
          </button>
          <button disabled={!!errors.length} onClick={() => commit(true)}>
            Copy
          </button>
          <button disabled={!!errors.length} onClick={() => play(d === all[key] ? key : commit())}>
            Test
          </button>
        </div>
        <div className="list">
          {Object.entries(d.cards)
            .sort(([a], [b]) => cards[a].type.localeCompare(cards[b].type))
            .map(([k, n]) => (
              <div className="row" key={k}>
                <button data-preview={cards[k].art} onClick={() => pick(k)}>
                  <b>{n}</b>
                  {cards[k].title}
                </button>
                {!isFixed && (
                  <>
                    <button aria-label={'Remove ' + cards[k].title} onClick={() => alter(k, n - 1)}>
                      −
                    </button>
                    <button aria-label={'Add ' + cards[k].title} onClick={() => alter(k, n + 1)}>
                      +
                    </button>
                  </>
                )}
              </div>
            ))}
        </div>
      </article>
      <article className="panel collection">
        <div className="row">
          <input
            placeholder="Search name, faction, subtype or text"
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
          Browse all sets · {supported.size} playable / {pool.length} indexed
        </label>
        <div className="gallery">
          {selected.map((c) => (
            <div key={c.id}>
              <button className="bare" data-preview={c.art} onClick={() => pick(c.id)}>
                <img loading="lazy" src={c.art} alt={c.title} />
              </button>
              {!supported.has(c.id) ? (
                <small>Catalog only</small>
              ) : (
                !isFixed &&
                playable.includes(c) &&
                c.type !== 'identity' && (
                  <button onClick={() => alter(c.id, (d.cards[c.id] || 0) + 1)}>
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
          <Details card={cards[info]} />
        </Modal>
      )}
    </section>
  )
}
