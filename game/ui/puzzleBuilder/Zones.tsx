import { useState, useRef } from 'react'
import { Select } from '../Select.tsx'
import { cards, type Card } from '../../catalog.ts'
import { central } from '../../engine/state.ts'
import { puzzleCounters, type Puzzle, type Slot } from '../../puzzles/types.ts'
import {
  eligible,
  hasRoom,
  idOf,
  isDeck,
  isId,
  onTable,
  owner,
  replaceZone,
  slots,
  zoneNames,
  zoneTitle,
} from '../../puzzles/editorZones.ts'
import { Icon } from '../icons.tsx'
import { typeLabel } from '../cards/labels.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { searchCards } from '../workshop/search.ts'
import { CardTile, CardSearch, useCatalog } from './CardPicker.tsx'
import './zones.css'

type Props = {
  puzzle: Puzzle
  change: (next: Puzzle) => void
  close: () => void
  zone: string
  setZone: (z: string) => void
  slot: number | null
  setSlot: (i: number | null) => void
}

export function Zones(props: Props) {
  return <Editor key={props.zone} {...props} />
}

function CardName({ card }: { card: Card }) {
  const language = useLanguage()
  return (
    <span className="ze-name">
      {language.card(card).title}
      <span>
        {[card.type, card.subtypes[0]]
          .filter(Boolean)
          .map(s => typeLabel(s, language.t))
          .join(' · ')}
      </span>
    </span>
  )
}

function Editor({ puzzle: p, change, close, zone, setZone, slot, setSlot }: Props) {
  const language = useLanguage(),
    { t, quantity } = language,
    art = useCardArt()
  const catalog = useCatalog()
  const [query, search] = useState('')
  const [first, setFirst] = useState(false)
  const [added, setAdded] = useState('')
  const [browse, setBrowse] = useState(false)
  const [within, find] = useState('')
  const [moving, setMoving] = useState(false)
  const grid = useRef<HTMLDivElement>(null)
  const zones = zoneNames(p)
  const pending = !zones.includes(zone)
  const site = zone.split('.')[1] ?? (central(zone) ? zone : '')
  const entries = slots(p, zone)
  const active = slot !== null && !!entries[slot]
  const ice = zone.startsWith('ice.')
  const order = ice ? t('Innermost first') : isDeck(zone) ? t('Top to bottom') : ''
  const identity = isId(zone)
  const newCard = hasRoom(p, zone)
  const copies = pending
    ? zones
        .filter(z => hasRoom(p, zone, z))
        .flatMap(z => slots(p, z).flatMap((s, i) => (eligible(p, zone, cards[idOf(s)]) ? [{ z, s, i }] : [])))
    : []
  const existing = !!copies.length && (moving || !newCard)
  const choices = active
    ? []
    : searchCards(
        query,
        catalog.filter(c => eligible(p, zone, c)),
        language
      )
  const matchingIds = new Set(choices.map(c => c.id))
  const results = copies.filter(({ s }) => matchingIds.has(idOf(s)))
  const count = existing ? results.length : choices.length
  const visible = new Set(
    searchCards(
      entries.length > 6 ? within : '',
      entries.map(s => cards[idOf(s)]),
      language
    )
  )
  const select = (i: number | null) => {
    setSlot(i)
    setAdded('')
    setBrowse(false)
  }
  const go = (z: string) => {
    setZone(z)
    select(null)
  }
  const add = (c: Card) => {
    const next = identity ? [c.id] : first ? [c.id, ...entries] : [...entries, c.id]
    change(replaceZone(p, zone, next))
    if (identity || onTable(zone)) select(first ? 0 : next.length - 1)
    else setAdded(language.card(c).title)
  }
  const occupied = zone.startsWith('root.remote') && entries.some(s => cards[idOf(s)].type !== 'upgrade')
  return (
    <section className={'zoneEditor ze-' + owner(zone)} data-pending={pending || undefined}>
      <div className="ze-bar">
        {!pending && (
          <Select aria-label={t('Zone')} value={zone} onChange={e => go(e.target.value)}>
            {['Corp', 'Runner', 'Servers'].map(group => (
              <optgroup key={group} label={t(group)}>
                {zones
                  .filter(z => (z.includes('.') ? group === 'Servers' : owner(z) === group.toLowerCase()))
                  .map(z => (
                    <option key={z} value={z}>
                      {zoneTitle(z, t)}
                      {isId(z) ? '' : ' (' + slots(p, z).length + ')'}
                    </option>
                  ))}
              </optgroup>
            ))}
          </Select>
        )}
        {site && (
          <div className="ze-tabs" role="group" aria-label={t('Server')}>
            {central(site) && (
              <button aria-pressed={zone === site} onClick={() => go(site)}>
                {t(site === 'hq' ? 'Hand' : site === 'rd' ? 'Deck' : 'Discard')}
              </button>
            )}
            <button aria-pressed={zone.startsWith('root.')} onClick={() => go('root.' + site)}>
              {t('Root')}
            </button>
            <button aria-pressed={ice} onClick={() => go('ice.' + site)}>
              {t('Ice')}
            </button>
          </div>
        )}
        {!!copies.length && (
          <div className="ze-tabs" role="group" aria-label={t('Cards')}>
            <button
              disabled={!newCard}
              aria-pressed={!existing}
              onClick={() => {
                setMoving(false)
                search('')
              }}
            >
              {t('Add')}
            </button>
            <button
              aria-pressed={existing}
              onClick={() => {
                setMoving(true)
                search('')
              }}
            >
              {t('Move existing')}
            </button>
          </div>
        )}
      </div>
      <div className="ze-body" data-browse={browse || undefined} data-empty={!entries.length || undefined}>
        {!!entries.length && !identity && (
          <button
            aria-label={t('Cards in zone')}
            aria-expanded={browse}
            className="ze-compact ze-browse"
            onClick={() => setBrowse(!browse)}
          >
            <Icon name="deck" />
            {t('Cards in zone')} <span>{entries.length}</span>
            <Icon name="chevron" />
          </button>
        )}
        {identity && !active && (
          <button className="ze-compact" onClick={() => select(0)}>
            {language.card(cards[idOf(entries[0])]).title}
          </button>
        )}
        {!!entries.length && (
          <div className="ze-list">
            <button className="ze-add" aria-pressed={!active} onClick={() => select(null)}>
              {identity ? t('Change identity') : '＋ ' + t('Add cards')}
            </button>
            <div className="ze-order">{order || zoneTitle(zone, t)}</div>
            {entries.length > 6 && (
              <input
                type="search"
                className="ze-filter"
                aria-label={t('Search cards')}
                placeholder={t('Search cards')}
                value={within}
                onChange={e => find(e.target.value)}
              />
            )}
            <div className="ze-scroll">
              {entries.map((s, i) => {
                const c = cards[idOf(s)]
                return (
                  visible.has(c) && (
                    <button
                      aria-pressed={slot === i}
                      key={i}
                      data-preview={art(c.art)}
                      className="ze-row"
                      onClick={() => select(i)}
                    >
                      {!identity && <span className="ze-num">{i + 1}</span>}
                      <img src={art(c.art)} loading="lazy" alt="" />
                      <CardName card={c} />
                    </button>
                  )
                )
              })}
              {!visible.size && <div className="ze-muted">{t('No matching cards')}</div>}
            </div>
          </div>
        )}
        {active ? (
          <CardDetails
            key={slot}
            puzzle={p}
            change={change}
            close={close}
            zone={zone}
            setZone={setZone}
            slot={slot}
            setSlot={select}
            order={order}
          />
        ) : (
          <div className="ze-palette">
            <CardSearch
              query={query}
              change={value => {
                search(value)
                setAdded('')
              }}
              results={grid}
            />
            <div className="ze-options">
              <span role="status">
                {!newCard && !existing
                  ? t('Card limit reached')
                  : added
                    ? '✓ ' + added
                    : !count
                      ? t('No matching cards')
                      : quantity(count, 'card')}
              </span>
              {order && !!entries.length && (
                <Select
                  aria-label={t('Order')}
                  value={first ? 'first' : 'last'}
                  onChange={e => setFirst(e.target.value === 'first')}
                >
                  <option value="first">{t(ice ? 'Innermost' : 'Top')}</option>
                  <option value="last">{t(ice ? 'Outermost' : 'Bottom')}</option>
                </Select>
              )}
            </div>
            {occupied && <div className="ze-muted ze-help">{t('Remove the asset or agenda to add another.')}</div>}
            {existing ? (
              <div className="ze-scroll ze-results" ref={grid}>
                {results.map(({ z, i, s }) => {
                  const c = cards[idOf(s)]
                  return (
                    <button
                      key={z + '.' + i}
                      data-preview={art(c.art)}
                      className="ze-row"
                      onClick={() => {
                        const from = replaceZone(
                          p,
                          z,
                          slots(p, z).filter((_, j) => j !== i)
                        )
                        change(replaceZone(from, zone, [s]))
                        select(0)
                      }}
                    >
                      <img src={art(c.art)} alt="" loading="lazy" />
                      <span className="ze-name">
                        {language.card(c).title}
                        <span>
                          {zoneTitle(z, t)} · #{i + 1}
                        </span>
                      </span>
                    </button>
                  )
                })}
              </div>
            ) : (
              newCard && (
                <div className="ze-scroll cp-grid" ref={grid}>
                  {choices.map(c => (
                    <CardTile key={c.id} card={c} add={!identity} onClick={() => add(c)} />
                  ))}
                </div>
              )
            )}
          </div>
        )}
      </div>
    </section>
  )
}

function CardDetails({
  puzzle: p,
  change,
  close,
  zone,
  setZone,
  slot: ix,
  setSlot,
  order,
}: Props & { slot: number; order: string }) {
  const { t } = useLanguage(),
    art = useCardArt()
  const [destination, setDestination] = useState('')
  const entries = slots(p, zone)
  const active = entries[ix]
  const current = cards[idOf(active)]
  const info = typeof active === 'string' ? { id: active } : active
  const installed = onTable(zone)
  const identity = isId(zone)
  const destinations = identity
    ? []
    : zoneNames(p).filter(z => z !== zone && hasRoom(p, z, zone) && eligible(p, z, current))
  const update = (s: Slot) =>
    change(
      replaceZone(
        p,
        zone,
        entries.map((old, j) => (ix === j ? s : old))
      )
    )
  const reorder = (to: number) => {
    const next = [...entries]
    next.splice(ix, 1)
    next.splice(to, 0, active)
    change(replaceZone(p, zone, next))
    setSlot(to)
  }
  const remaining = () =>
    replaceZone(
      p,
      zone,
      entries.filter((_, j) => ix !== j)
    )
  const move = () => {
    const list = slots(p, destination)
    change(replaceZone(remaining(), destination, [...list, active]))
    setZone(destination)
    setSlot(list.length)
  }
  const setCounter = (key: string, n: number) => {
    if (!Number.isInteger(n) || n < 0 || n > 99) return
    update({ ...info, counters: { ...info.counters, [key]: n } })
  }
  const counterNames: Record<string, string> = {
    badPub: t('Bad publicity'),
    advancement: t('Advancement counters'),
    power: t('Power counters'),
    agenda: t('Agenda counters'),
    credit: t('Credits'),
    virus: t('Virus counters'),
  }
  return (
    <div className="ze-detail">
      <div className="ze-current">
        <img src={art(current.art)} data-preview={art(current.art)} alt="" />
        <div>
          <CardName card={current} />
          {installed && current.side === 'corp' && current.type !== 'agenda' && (
            <label className="ze-check">
              <input
                type="checkbox"
                checked={info.rezzed ?? zone.startsWith('ice.')}
                onChange={e => update({ ...info, rezzed: e.target.checked })}
              />
              {t('Rezzed')}
            </label>
          )}
          {identity && <button onClick={() => setSlot(null)}>{t('Change identity')}</button>}
        </div>
      </div>
      {entries.length > 1 && (
        <div className="ze-options">
          <span>{order || t('Order')}</span>
          <div className="ze-step">
            <button disabled={!ix} aria-label={t('Previous')} onClick={() => reorder(ix - 1)}>
              ↑
            </button>
            <Select aria-label={t('Order')} value={ix} onChange={e => reorder(+e.target.value)}>
              {entries.map((_, i) => (
                <option key={i} value={i}>
                  {i + 1}
                </option>
              ))}
            </Select>
            <button disabled={ix === entries.length - 1} aria-label={t('Next')} onClick={() => reorder(ix + 1)}>
              ↓
            </button>
          </div>
        </div>
      )}
      {installed && (
        <div className="ze-counters">
          {Object.entries(info.counters ?? {}).map(([key, n]) => (
            <div className="ze-options" key={key}>
              <span>{counterNames[key] ?? key}</span>
              <div className="ze-step">
                <button
                  aria-label={(counterNames[key] ?? key) + ' −1'}
                  disabled={!n}
                  onClick={() => setCounter(key, n - 1)}
                >
                  −
                </button>
                <input
                  aria-label={counterNames[key] ?? key}
                  type="number"
                  min="0"
                  max="99"
                  value={n}
                  onFocus={e => e.target.select()}
                  onChange={e => setCounter(key, +e.target.value)}
                />
                <button
                  aria-label={(counterNames[key] ?? key) + ' +1'}
                  disabled={n === 99}
                  onClick={() => setCounter(key, n + 1)}
                >
                  +
                </button>
              </div>
            </div>
          ))}
          {puzzleCounters.some(k => info.counters?.[k] === undefined) && (
            <Select aria-label={t('Add counter')} value="" onChange={e => setCounter(e.target.value, 1)}>
              <option value="" disabled>
                ＋ {t('Add counter')}
              </option>
              {puzzleCounters
                .filter(k => info.counters?.[k] === undefined)
                .map(k => (
                  <option key={k} value={k}>
                    {counterNames[k]}
                  </option>
                ))}
            </Select>
          )}
        </div>
      )}
      {!identity && (
        <>
          <div className="ze-actions">
            <Select value={destination} aria-label={t('Move to')} onChange={e => setDestination(e.target.value)}>
              <option value="">{t('Move to')}…</option>
              {destinations.map(z => (
                <option key={z} value={z}>
                  {zoneTitle(z, t)}
                  {isDeck(z) ? ' · ' + t('Bottom') : ''}
                </option>
              ))}
            </Select>
            {destination ? (
              <button onClick={move}>{t('Move')}</button>
            ) : (
              <button
                className="ze-remove"
                onClick={() => {
                  const next = remaining()
                  change(next)
                  setSlot(null)
                  if (!zoneNames(next).includes(zone)) close()
                }}
              >
                {t('Remove')}
              </button>
            )}
          </div>
          {destination && !onTable(destination) && Object.values(info.counters ?? {}).some(Boolean) && (
            <div className="ze-muted">{t('Moving here clears counters.')}</div>
          )}
          <button className="ze-compact" onClick={() => setSlot(null)}>
            ＋ {t('Add cards')}
          </button>
        </>
      )}
    </div>
  )
}
