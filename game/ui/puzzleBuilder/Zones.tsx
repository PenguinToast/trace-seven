import type { LocalizedTitle } from '../i18n/slots.ts'
import { cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { visibleLimit } from '../disabled.ts'
import { useState, useRef } from 'react'
import { Select } from '../Select.tsx'
import { cards, type Card } from '../../catalog.ts'
import { central } from '../../engine/state.ts'
import { hostHasRoom, hostRule, isTrojan } from '../../puzzles/hosting.ts'
import { hostedCards, puzzleCounters, startsFaceup, type Puzzle, type Slot } from '../../puzzles/types.ts'
import {
  arrangeZone,
  canMove,
  eligible,
  hasRoom,
  hostedZone,
  hostOf,
  hostPosition,
  installedZone,
  idOf,
  isDeck,
  isId,
  moveSlot,
  onTable,
  owner,
  replaceZone,
  setupZones,
  siteTitle,
  slots,
} from '../../puzzles/editorZones.ts'
import { Icon } from '../icons.tsx'
import { typeLabel } from '../cards/labels.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { searchCards } from '../workshop/search.ts'
import { CardTile, CardSearch, useCatalog } from './CardPicker.tsx'
import { counterNames, useZoneLabel } from './zoneLabels.ts'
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

function CardName({ card, detail }: { card: Card; detail?: string }) {
  const language = useLanguage()
  return (
    <span className="ze-name">
      {cardLabel(language.card(card).title)}
      <span>
        {detail ?? [card.type, card.subtypes[0]]
          .filter(Boolean)
          .map(s => typeLabel(s, language.t))
          .join(' · ')}
      </span>
    </span>
  )
}

function CardRow({ card, index, detail, selected, pick }: {
  card: Card; index?: number; detail?: string; selected?: boolean; pick: () => void
}) {
  const art = useCardArt()(card.art)
  return <button aria-pressed={selected} data-preview={art} className="ze-row" onClick={pick}>
    {index !== undefined && <span className="ze-num">{index + 1}</span>}
    <img src={art} loading="lazy" alt="" />
    <CardName card={card} detail={detail} />
  </button>
}

function Editor({ puzzle: p, change, close, zone, setZone, slot, setSlot }: Props) {
  const language = useLanguage(),
    { t, quantity } = language,
    label = useZoneLabel(p)
  const catalog = useCatalog()
  const [query, search] = useState('')
  const [first, setFirst] = useState(false)
  const [added, setAdded] = useState<LocalizedTitle | ''>('')
  const [browse, setBrowse] = useState(false)
  const [within, find] = useState('')
  const [moving, setMoving] = useState(false)
  const [trojan, setTrojan] = useState<Card>()
  const grid = useRef<HTMLDivElement>(null)
  const zones = setupZones(p)
  const host = hostOf(p, zone)
  const pending = !zones.includes(zone)
  const site = zone.split('.')[1] ?? (central(zone) ? zone : '')
  const entries = slots(p, zone)
  const active = slot !== null && !!entries[slot]
  const ice = !host && zone.startsWith('ice.')
  const order = ice ? t('Innermost first') : isDeck(zone) ? t('Top to bottom') : ''
  const identity = isId(zone)
  const newCard = hasRoom(p, zone)
  const copies = pending || (host && !active)
    ? zones
        .filter(z => !isId(z) && z !== zone)
        .flatMap(z => slots(p, z).flatMap((s, i) => canMove(p, z, i, zone) ? [{ z, s, i }] : []))
    : []
  const existing = !!copies.length && (moving || !newCard)
  const choices = active
    ? []
    : searchCards(
        query,
        catalog.filter(c => eligible(p, zone, c) || (zone === 'rig' && isTrojan(c))),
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
    setTrojan(undefined)
  }
  const go = (z: string) => {
    setZone(z)
    select(null)
  }
  const add = (c: Card) => {
    if (zone === 'rig' && isTrojan(c)) return setTrojan(c)
    const indexes = [...entries.keys()]
    const next = identity ? [c.id] : first ? [c.id, ...indexes] : [...indexes, c.id]
    change(arrangeZone(p, zone, next))
    if (identity || onTable(zone)) select(first ? 0 : next.length - 1)
    else setAdded(language.card(c).title)
  }
  const iceZones = trojan ? zones.filter(z => {
    const h = hostOf(p, z)
    return h && cards[idOf(h.slot)].type === 'ice'
  }) : []
  const hosts = trojan ? iceZones.filter(z => eligible(p, z, trojan) && hasRoom(p, z)) : []
  const visibleZones = zones.filter(z => !hostPosition(z) || z === zone || slots(p, z).length)
  const groups = ['Corp', 'Runner', 'Servers']
  if (visibleZones.some(hostPosition)) groups.push('Hosted')
  const occupied = !host && zone.startsWith('root.remote') && entries.some(s => cards[idOf(s)].type !== 'upgrade')
  return (
    <section className={'zoneEditor ze-' + (host ? hostRule(host.slot)!.side : owner(zone))} data-pending={pending || undefined}>
      <div className="ze-bar">
        {!pending && (
          <Select aria-label={t('Zone')} value={zone} onChange={e => go(e.target.value)}>
            {groups.map(group => (
              <optgroup key={group} label={t(catalogKey(group))}>
                {visibleZones
                  .filter(z => hostPosition(z) ? group === 'Hosted'
                    : z.includes('.') ? group === 'Servers' : owner(z) === group.toLowerCase())
                  .map(z => (
                    <option key={z} value={z}>
                      {label(z)}
                      {isId(z) ? '' : ' (' + slots(p, z).length + ')'}
                    </option>
                  ))}
              </optgroup>
            ))}
          </Select>
        )}
        {host ? (
          <button className="ze-host" onClick={() => { setZone(host.zone); select(host.index) }}>
            ← {typeLabel(cards[idOf(host.slot)].type, t)}
          </button>
        ) : site && (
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
          <div className="ze-tabs ze-source" role="group" aria-label={t('Cards')}>
            <button
              disabled={visibleLimit(!newCard, 'selection')}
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
            {cardLabel(language.card(cards[idOf(entries[0])]).title)}
          </button>
        )}
        {!!entries.length && (
          <div className="ze-list">
            <button className="ze-add" aria-pressed={!active} onClick={() => select(null)}>
              {identity ? t('Change identity') : '＋ ' + t('Add cards')}
            </button>
            <div className="ze-order">{order || label(zone)}</div>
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
                return visible.has(c) && <CardRow key={i} card={c} index={identity ? undefined : i}
                  detail={zone === 'archives' ? t(startsFaceup(s) ? 'Faceup' : 'Facedown') : undefined}
                  selected={slot === i} pick={() => select(i)} />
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
        ) : trojan ? (
          <div className="ze-palette ze-host-picker">
            <div className="ze-options">
              <span>{t('Host {0} on which ice?', { 0: cardLabel(language.card(trojan).title) })}</span>
              <button onClick={() => setTrojan(undefined)}>{t('Cancel')}</button>
            </div>
            <div className="ze-order">{hosts.length ? t('Innermost first')
              : iceZones.length ? t('Card limit reached') : t('Add ice that can host a trojan first.')}</div>
            <div className="ze-scroll ze-results">
              {hosts.map(z => {
                const h = hostOf(p, z)!
                const s = h.slot
                const status = typeof s === 'object' && s.rezzed === false ? t('Unrezzed') : t('Rezzed')
                return <CardRow key={z} card={cards[idOf(s)]} index={h.index}
                  detail={siteTitle(h.zone.split('.')[1], t) + ' · ' + status} pick={() => {
                    const programs = slots(p, z)
                    change(replaceZone(p, z, [...programs, trojan.id]))
                    setZone(z)
                    select(programs.length)
                  }} />
              })}
            </div>
          </div>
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
                    <CardRow
                      key={z + '.' + i}
                      card={c}
                      detail={label(z) + ' · #' + (i + 1)}
                      pick={() => {
                        const next = moveSlot(p, z, i, zone)
                        change(next.puzzle)
                        setZone(next.zone)
                        select(next.index)
                      }}
                    />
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
    label = useZoneLabel(p),
    art = useCardArt()
  const [destination, setDestination] = useState('')
  const entries = slots(p, zone)
  const active = entries[ix]
  const current = cards[idOf(active)]
  const info = typeof active === 'string' ? { id: active } : active
  const host = hostOf(p, zone)
  const rule = host && hostRule(host.slot)
  const installed = installedZone(p, zone)
  const identity = isId(zone)
  const ice = current.type === 'ice'
  const hosted = hostedCards(active)
  const childrenZone = hostedZone(zone, ix)
  const showHosted = (index: number | null) => {
    setZone(childrenZone)
    setSlot(index)
  }
  const zones = setupZones(p)
  const childrenRule = zones.includes(childrenZone) ? hostRule(active) : undefined
  const destinations = identity ? [] : zones.filter(z => canMove(p, zone, ix, z))
  const update = (s: Slot) =>
    change(
      replaceZone(
        p,
        zone,
        entries.map((old, j) => (ix === j ? s : old))
      )
    )
  const reorder = (to: number) => {
    const next = [...entries.keys()]
    next.splice(ix, 1)
    next.splice(to, 0, ix)
    change(arrangeZone(p, zone, next))
    setSlot(to)
  }
  const remaining = () => arrangeZone(p, zone, [...entries.keys()].filter(j => ix !== j))
  const move = () => {
    const next = moveSlot(p, zone, ix, destination)
    change(next.puzzle)
    setZone(next.zone)
    setSlot(next.index)
  }
  const setCounter = (key: string, n: number) => {
    if (!Number.isInteger(n) || n < 0 || n > 99) return
    update({ ...info, counters: { ...info.counters, [key]: n } })
  }
  const counterName = (key: string) => t(catalogKey(counterNames[key as keyof typeof counterNames] ?? key))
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
                checked={info.rezzed ?? ice}
                disabled={visibleLimit(!!hosted.length && !hostRule({ ...info, rezzed: !(info.rezzed ?? ice) }), 'status')}
                onChange={e => update({ ...info, rezzed: e.target.checked })}
              />
              {t('Rezzed')}
            </label>
          )}
          {rule && (
            <div className="ze-muted">
              {t(rule.installed ? 'Installed' : 'Uninstalled')}
              {rule.face === 'down' && ' · ' + t('Facedown')}
            </div>
          )}
          {(zone === 'archives' || rule?.face === 'either') && (
            <label className="ze-check">
              <input type="checkbox" checked={startsFaceup(active)}
                onChange={e => update({ ...info, faceup: e.target.checked })} />
              {t('Faceup')}
            </label>
          )}
          {identity && <button onClick={() => setSlot(null)}>{t('Change identity')}</button>}
        </div>
      </div>
      {childrenRule && (
        <div className="ze-hosted" role="group" aria-label={t('Hosted')} data-side={childrenRule.side}>
          {hosted.map((s, i) => {
            const child = typeof s === 'string' ? { id: s } : s
            const counters = Object.entries(child.counters ?? {}).map(([k, n]) => counterName(k) + ' · ' + n)
            const detail = childrenRule.installed ? counters.join(' / ') || undefined
              : t(childrenRule.face === 'down' || !startsFaceup(s) ? 'Facedown' : 'Faceup')
            return <CardRow key={i} index={i} card={cards[child.id]} detail={detail} pick={() => showHosted(i)} />
          })}
          {hostHasRoom(active, childrenRule) && (
            <button onClick={() => showHosted(null)}>＋ {t(ice ? 'Host a trojan' : 'Host a card')}</button>
          )}
        </div>
      )}
      {entries.length > 1 && (
        <div className="ze-options">
          <span>{order || t('Order')}</span>
          <div className="ze-step">
            <button disabled={visibleLimit(!ix, 'position')} aria-label={t('Previous')} onClick={() => reorder(ix - 1)}>
              ↑
            </button>
            <Select aria-label={t('Order')} value={ix} onChange={e => reorder(+e.target.value)}>
              {entries.map((_, i) => (
                <option key={i} value={i}>
                  {i + 1}
                </option>
              ))}
            </Select>
            <button disabled={visibleLimit(ix === entries.length - 1, 'position')} aria-label={t('Next')} onClick={() => reorder(ix + 1)}>
              ↓
            </button>
          </div>
        </div>
      )}
      {installed && (
        <div className="ze-counters">
          {Object.entries(info.counters ?? {}).map(([key, n]) => (
            <div className="ze-options" key={key}>
              <span>{counterName(key)}</span>
              <div className="ze-step">
                <button
                  aria-label={counterName(key) + ' −1'}
                  disabled={visibleLimit(!n, 'count')}
                  onClick={() => setCounter(key, n - 1)}
                >
                  −
                </button>
                <input
                  aria-label={counterName(key)}
                  type="number"
                  min="0"
                  max="99"
                  value={n}
                  onFocus={e => e.target.select()}
                  onChange={e => setCounter(key, +e.target.value)}
                />
                <button
                  aria-label={counterName(key) + ' +1'}
                  disabled={visibleLimit(n === 99, 'count')}
                  onClick={() => setCounter(key, n + 1)}
                >
                  +
                </button>
              </div>
            </div>
          ))}
          {puzzleCounters.some(k => info.counters?.[k] === undefined) && (
            <Select aria-label={t('Add counter')} value="" onChange={e => setCounter(e.target.value, 1)}>
              <option value="" disabled={visibleLimit(true, 'selection')}>
                ＋ {t('Add counter')}
              </option>
              {puzzleCounters
                .filter(k => info.counters?.[k] === undefined)
                .map(k => (
                  <option key={k} value={k}>
                    {counterName(k)}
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
                  {label(z)}
                  {isDeck(z) ? ' · ' + t('Bottom') : ''}
                </option>
              ))}
            </Select>
            {destination ? (
              <button onClick={move}>{t('Move')}</button>
            ) : (
              <button
                className="ze-remove"
                disabled={visibleLimit(!!hosted.length, 'status')}
                onClick={() => {
                  const next = remaining()
                  change(next)
                  setSlot(null)
                  if (!setupZones(next).includes(zone)) close()
                }}
              >
                {t('Remove')}
              </button>
            )}
          </div>
          {!destination && !!hosted.length && <div className="ze-muted">{t('Move or remove the hosted cards first.')}</div>}
          {destination && !installedZone(p, destination) && Object.values(info.counters ?? {}).some(Boolean) && (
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
