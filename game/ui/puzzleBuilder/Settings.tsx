import { cardLabel } from '../cards/names.ts'
import { display } from '../i18n/slots.ts'
import { catalogKey } from '../i18n/messages.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { visibleLimit } from '../disabled.ts'
import { useId, useLayoutEffect, useRef, useState } from 'react'
import { parseStop, pauseSettings } from '../../engine/timing.ts'
import { TimingOptions } from '../table/TimingOptions.tsx'
import { Modal } from '../shared.tsx'
import { Select } from '../Select.tsx'
import { CardPicker } from './CardPicker.tsx'
import { SetupHelp } from './SetupHelp.tsx'
import { cards, type Card } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { levels } from '../puzzleLibrary.ts'
import type { Language } from '../i18n/translator.ts'
import { puzzleIntelFacts } from '../../puzzles/intel.ts'
import { puzzleIntelRow, puzzleGoalMessage } from '../../puzzles/messages.ts'
import { openingSide, puzzleCounters, puzzleIntelLimit, type Puzzle, type PuzzleCounter, type PuzzleIntel } from '../../puzzles/types.ts'
import { counterOn } from '../../cardCounters.ts'
import { setupPile } from '../../puzzles/zones.ts'
import { Icon } from '../icons.tsx'
import { idOf, installedZone, isId, setupSelection, setupZones, slots, siteNames, siteTitle } from '../../puzzles/editorZones.ts'
import { counterNames, useZoneLabel, zoneLabel } from './zoneLabels.ts'
import { changeOpening } from '../../puzzles/turnHistory.ts'
import { TurnHistory } from './TurnHistory.tsx'
import './settings.css'

type Props = { puzzle: Puzzle; change: (p: Puzzle) => void }
type CardField = 'Goal card' | 'Cover card'
const values = (n: number) =>
  Array.from({ length: n }, (_, i) => (
    <option value={i + 1} key={i}>
      {i + 1}
    </option>
  ))
function amount(label: string, n: number, min: number, max: number, adjust: (n: number) => void) {
  return (
    <label>
      {label}
      <input
        type="number"
        min={min}
        max={max}
        value={n}
        onFocus={e => e.target.select()}
        onChange={e => {
          const v = +e.target.value
          if (Number.isInteger(v) && v >= min && v <= max) adjust(v)
        }}
      />
    </label>
  )
}

export function Goal({ puzzle: p, change }: Props) {
  const language = useLanguage(),
    { t, translate } = language,
    art = useCardArt()
  const update = (patch: Partial<Puzzle>) => change(changeOpening(p, { ...p, ...patch }))
  const objective = p.target
  const runner = p.side === 'runner'
  const changeSide = (side: Puzzle['side']) => {
    if (side === p.side) return
    const target: Puzzle['target'] =
      objective.kind === 'trash'
        ? { kind: 'trash', count: objective.count }
        : objective.kind === 'points'
          ? objective
          : { ...objective, kind: side === 'corp' ? 'score' : 'steal' }
    update({ side, target, active: p.active === side ? undefined : p.active })
  }
  const sites = new Set(siteNames(p))
  if ('server' in objective && objective.server) sites.add(objective.server)
  const inPlay = new Set(setupZones(p).flatMap(z => slots(p, z).map(idOf)))
  const target =
    objective.kind === 'score' || objective.kind === 'steal' || objective.kind === 'trash' ? objective : undefined
  const allowed = (c: Card) =>
    objective.kind === 'trash'
      ? c.side !== p.side && !['identity', 'operation', 'event'].includes(c.type)
      : c.type === 'agenda'
  const anyLabel = t(objective.kind === 'trash' ? 'Any installed opponent card' : 'Any agenda')
  const [picker, open] = useState<CardField>()
  const [timingSide, openTiming] = useState<Puzzle['side']>()
  const timingLabel = (side: Puzzle['side']) => t(side === 'runner' ? 'Runner' : 'Corp') + ' · ' + t('Starting timing')
  function setTiming(side: Puzzle['side'], key: string) {
    const timing = { ...p.timing }
    const settings = { ...timing[side] }
    if (key === pauseSettings.all.key) settings.manualWindows = !settings.manualWindows
    else {
      const stop = parseStop(key, side)
      if (!stop) return
      settings.stops = { ...settings.stops }
      if (stop.mode === 'smart') delete settings.stops[stop.name]
      else settings.stops[stop.name] = stop.mode
    }
    if (settings.manualWindows || Object.keys(settings.stops ?? {}).length) timing[side] = settings
    else delete timing[side]
    update({ timing: timing.corp || timing.runner ? timing : undefined })
  }
  const origin = useRef<{ field: CardField; top: number } | null>(null)
  const controls = useRef<HTMLElement>(null)
  const prefix = useId()
  const key = (name: CardField) => prefix + (name === 'Cover card' ? 'cover' : 'goal')
  useLayoutEffect(() => {
    if (picker || !origin.current) return
    const { top, field } = origin.current
    const d = controls.current?.closest('dialog')
    if (d) d.scrollTop = top
    document.getElementById(key(field))?.focus({ preventScroll: true })
    origin.current = null
  }, [picker])
  function choose(name: CardField) {
    origin.current = { field: name, top: controls.current?.closest('dialog')?.scrollTop ?? 0 }
    open(name)
  }
  function cardField(name: CardField, card?: Card) {
    const value = card ? cardLabel(language.card(card).title) : anyLabel
    return (
      <label>
        {t(name)}
        <button
          type="button"
          className="ps-choose"
          id={key(name)}
          aria-label={t(name)}
          aria-describedby={key(name) + 'value'}
          onClick={() => choose(name)}
        >
          {name === 'Goal card' && card && <img src={art(card.art)} alt="" />}
          <span id={key(name) + 'value'}>{value}</span>
          <Icon name="search" />
        </button>
      </label>
    )
  }
  if (picker) {
    const cover = picker === 'Cover card'
    return (
      <section className={'pSettings ps-' + p.side}>
        <CardPicker
          title={t(picker)}
          onBack={() => open(undefined)}
          prioritized={inPlay}
          value={cover ? p.art : (target?.card ?? '')}
          anyLabel={cover ? undefined : anyLabel}
          filter={cover ? undefined : allowed}
          onChoose={id => {
            if (cover && id !== p.art) update({ art: id })
            if (!cover && target && id !== (target.card ?? '')) update({ target: { ...target, card: id || undefined } })
            open(undefined)
          }}
        />
      </section>
    )
  }
  const turns = p.turns ?? 1
  return <>
    <section ref={controls} className={'pSettings ps-' + p.side}>
      <div className="ps-preview" role="status">
        <Icon name="flag" />
        <span>{translate(puzzleGoalMessage(p))}</span>
      </div>
      <div className="ps-row ps-primary">
        <label>
          {t('Solver')}
          <Select value={p.side} onChange={e => changeSide(e.target.value as Puzzle['side'])}>
            <option value="runner">{t('Runner')}</option>
            <option value="corp">{t('Corp')}</option>
          </Select>
        </label>
        <label>
          {t('Goal')}
          <Select
            value={objective.kind}
            onChange={e => update({ target: { kind: e.target.value as Puzzle['target']['kind'] } })}
          >
            {runner ? <option value="steal">{t('Steal')}</option> : <option value="score">{t('Score')}</option>}
            <option value="points">{t('Agenda points')}</option>
            <option value="trash">{t('Trash cards')}</option>
            {!runner && <option value="flatline">{t('Flatline')}</option>}
          </Select>
        </label>
        <label>
          {t('Solver turns')}
          <Select value={turns} onChange={e => update({ turns: +e.target.value })}>
            {values(5)}
          </Select>
        </label>
      </div>
      {(objective.kind === 'score' || objective.kind === 'steal' || objective.kind === 'trash') && (
        <div className="ps-row ps-limits">
          {amount(t('Count'), objective.count ?? 1, 1, 99, count => update({ target: { ...objective, count } }))}
          {objective.kind !== 'trash' && (
            <label>
              {t('Server')}
              <Select
                value={objective.server ?? ''}
                onChange={e => update({ target: { ...objective, server: e.target.value || undefined } })}
              >
                <option value="">{t('Any server')}</option>
                {[...sites].map(site => (
                  <option key={site} value={site}>
                    {siteTitle(site, t)}
                  </option>
                ))}
              </Select>
            </label>
          )}
          {cardField('Goal card', objective.card ? cards[objective.card] : undefined)}
        </div>
      )}
      <h3>{t('Starting position')}</h3>
      <div className="ps-row ps-opening">
        <label>
          {t('Active player')}
          <Select value={openingSide(p)} onChange={e => {
            const active = e.target.value as Puzzle['side']
            update({ active: active === p.side ? undefined : active })
          }}>
            <option value="runner">{t('Runner')}</option>
            <option value="corp">{t('Corp')}</option>
          </Select>
        </label>
        {amount(t(openingSide(p) === 'corp' ? 'Corp' : 'Runner') + ' · ' + t('Clicks'), p.clicks, 0, 12, clicks => update({ clicks }))}
      </div>
      <div className="ps-row ps-stats">
        {amount(t('Corp') + ' · ' + t('Credits'), p.corp.credits, 0, 999, credits =>
          update({ corp: { ...p.corp, credits } })
        )}
        {amount(t('Runner') + ' · ' + t('Credits'), p.runner.credits, 0, 999, credits =>
          update({ runner: { ...p.runner, credits } })
        )}
        {amount(t('Tags'), p.runner.tags ?? 0, 0, 99, tags => update({ runner: { ...p.runner, tags } }))}
      </div>
      <TurnHistory puzzle={p} change={change} />
      <h3>{t('Timing')}</h3>
      <div className="ps-row ps-hints ps-timing">
        {(['corp', 'runner'] as const).map(side => {
          const settings = p.timing?.[side]
          const mode = settings?.manualWindows ? 'All windows'
            : Object.values(settings?.stops ?? {}).some(policy => policy !== 'smart') ? 'Custom' : 'Default'
          return <button key={side} aria-haspopup="dialog" aria-label={timingLabel(side) + ' · ' + t(mode)}
            onClick={() => openTiming(side)}>
            {t(side === 'runner' ? 'Runner' : 'Corp')}
            <span data-custom={mode !== 'Default' || undefined}>{t(mode)}</span><Icon name="chevron" />
          </button>
        })}
      </div>
      <h3>{t('Puzzle')}</h3>
      <div className="ps-row ps-entry">
        <label className="ps-art" htmlFor={key('Cover card')} data-preview={art(cards[p.art].art)}>
          <img src={art(cards[p.art].art)} alt="" />
        </label>
        <label>
          {t('Title')}
          <input
            value={p.title}
            placeholder={t('New puzzle')}
            maxLength={120}
            onChange={e => update({ title: e.target.value })}
          />
        </label>
        <label>
          {t('Difficulty')}
          <Select value={p.difficulty} onChange={e => update({ difficulty: +e.target.value as Puzzle['difficulty'] })}>
            {levels.map((name, i) => (
              <option key={i} value={i + 1}>
                {t(name)}
              </option>
            ))}
          </Select>
        </label>
        {cardField('Cover card', cards[p.art])}
      </div>
    </section>
    {timingSide && <Modal label={timingLabel(timingSide)} close={() => openTiming(undefined)}>
      <h2>{timingLabel(timingSide)}</h2>
      <TimingOptions view={{ side: timingSide, ...p.timing?.[timingSide] }} pressed={key => setTiming(timingSide, key)} />
    </Modal>}
  </>
}

function preview(p: Puzzle, entry: PuzzleIntel, { translate, t }: Language) {
  try {
    const row = puzzleIntelRow(puzzleIntelFacts({ ...p, intel: [entry] })[0])
    return typeof row === 'string' ? (
      row
    ) : (
      <>
        <b>{translate(row.label)}</b> {translate(row.value)}
      </>
    )
  } catch {
    return <span role="alert">{t('This fact no longer matches the position. Edit or remove it.')}</span>
  }
}
function Disclosure({ p, entry, set }: { p: Puzzle; entry: PuzzleIntel; set: (v: PuzzleIntel) => void }) {
  const language = useLanguage(), { t } = language
  const label = useZoneLabel(p)
  if (typeof entry === 'string')
    return (
      <input
        aria-label={t('Notes')}
        placeholder={t('What should the solver know?')}
        value={entry}
        maxLength={2000}
        onChange={e => set(e.target.value)}
      />
    )
  if (!('zone' in entry)) return null
  const root = entry.zone + (entry.server ? '.' + entry.server : '')
  const hosts = entry.hosts ?? []
  const zone = [root, ...hosts.map(h => h.position)].join('/')
  const zones = setupZones(p).filter(z => !isId(z))
  const pile = setupPile(p, entry)
  const valid = zones.includes(zone) && !!pile
  const size = pile?.length ?? 0
  const order = !!hosts.length || entry.zone === 'ice' || ['rd', 'stack'].includes(entry.zone)
  const show = entry.show ?? 'cards'
  const { counter, count } = entry
  const range = entry.start !== undefined || count !== undefined
  const start = entry.start ?? 1
  const available = Math.max(0, size - start + 1)
  const base = { zone: entry.zone, server: entry.server, hosts: entry.hosts }
  const counters = valid && size > 0 && installedZone(p, zone)
  const chooseZone = (z: string) => {
    const next = setupSelection(p, z)
    // The setup menu names every host. The solver only sees its position
    // until the author explicitly reveals that particular card.
    set({ ...next, hosts: next.hosts?.map(({ position }) => ({ position })), show: 'count' })
  }
  type Format = typeof show | 'counter'
  const format = (kind: Format) => {
    if (kind === 'counter') {
      if (!pile?.length) return
      const first = Math.min(start, size)
      const value = puzzleCounters.find(k => counterOn(pile[first - 1], k)) ??
        (cards[idOf(pile[first - 1])].side === 'runner' ? 'virus' : 'advancement')
      set({ ...base, counter: value, start: first })
    } else if (counter) {
      // Changing format should not widen a one-card disclosure.
      set({ ...base, show: kind, start, count: 1 })
    } else set({ ...entry, show: kind })
  }
  // An old host name or slot can no longer match, even if the zone exists.
  // Leave the old selection visible until the author chooses the new one.
  return (
    <div className="ps-factChoices">
      <Select aria-label={t('Zone')} aria-invalid={!valid || undefined} value={valid ? zone : ''}
        onChange={e => chooseZone(e.target.value)}>
        {!valid && <option value="" disabled={visibleLimit(true, 'selection')}>{zoneLabel(root, hosts, language)}</option>}
        {zones.map(z => <option value={z} key={z}>{label(z)}</option>)}
      </Select>
      <Select
        aria-label={t('Show')}
        value={counter ? 'counter' : !order && show === 'contents' ? 'cards' : show}
        onChange={e => format(e.target.value as Format)}
      >
        <option value="count">{t('Count')}</option>
        <option value="types">{t('Card type')}</option>
        <option value="cards">{t(order ? 'Names & order' : 'Card names')}</option>
        {order && <option value="contents">{t('Card names')}</option>}
        {(counters || counter) && <option value="counter" disabled={visibleLimit(!counters, 'status')}>{t('Card name & counter')}</option>}
      </Select>
      {counter ? (
        <>
          <Select aria-label={t('Counter')} value={counter}
            onChange={e => set({ ...entry, counter: e.target.value as PuzzleCounter })}>
            {puzzleCounters.map(k => <option key={k} value={k}>{t(catalogKey(counterNames[k]))}</option>)}
          </Select>
          <Select aria-label={t('Card')} className="ps-cardSlot" value={start}
            onChange={e => set({ ...entry, start: +e.target.value })}>
            {start > size && <option disabled={visibleLimit(true, 'selection')} value={start}>#{start}</option>}
            {pile?.map((s, i) => <option key={i} value={i + 1}>#{i + 1} · {cardLabel(language.card(cards[idOf(s)]).title)}</option>)}
          </Select>
        </>
      ) : (
        <Select
          aria-label={t('Cards')}
          value={range ? 'some' : 'all'}
          onChange={e => set(e.target.value === 'some' ? { ...base, show, start: 1, count: 1 } : { ...base, show })}
        >
          <option value="all">{t('Whole zone')}</option>
          {(range || size > 0) && <option value="some">{t('Specific slots')}</option>}
        </Select>
      )}
      {!counter && range && (
        <div className="ps-range">
          <label>
            {t('First slot')}
            <Select
              value={start}
              onChange={e =>
                set({
                  ...entry,
                  start: +e.target.value,
                  count: Math.min(entry.count ?? size, size + 1 - Number(e.target.value)),
                })
              }
            >
              {values(size)}
              {start > size && (
                <option disabled={visibleLimit(true, 'selection')} value={start}>
                  {start}
                </option>
              )}
            </Select>
          </label>
          <label>
            {t('Cards')}
            <Select value={entry.count ?? available} onChange={e => set({ ...entry, count: +e.target.value })}>
              {values(available)}
              {entry.count && entry.count > available && (
                <option disabled={visibleLimit(true, 'selection')} value={entry.count}>
                  {entry.count}
                </option>
              )}
            </Select>
          </label>
          {order && !hosts.length && <span className="ps-muted">{t(entry.zone === 'ice' ? 'Innermost first' : 'Top to bottom')}</span>}
        </div>
      )}
      {valid && setupSelection(p, zone).hosts?.map(({ position, id }, i) => (
        <label key={i} className="ps-revealHost">
          <input type="checkbox" checked={!!hosts[i].id}
            onChange={e => set({ ...entry, hosts: hosts.map((h, j) =>
              j !== i ? h : e.target.checked ? { position, id } : { position }) })} />
          <span>{t('Reveal host name')} · #{position} {cardLabel(language.card(cards[id]).title)}</span>
        </label>
      ))}
    </div>
  )
}

export function Notes({ puzzle: p, change }: Props) {
  const language = useLanguage(),
    { t } = language
  const intel = p.intel ?? []
  const facts = (list: PuzzleIntel[]) => change({ ...p, intel: list })
  return (
    <section className={'pSettings ps-' + p.side}>
      <h3 aria-label={t('Starting position')}>
        {t('Starting position')}
        <SetupHelp label={t('Starting position')} help={t('These facts stay visible as the solver plays.')} />
      </h3>
      {intel.map((entry, i) => (
        <div key={i} className="ps-fact">
          <div>
            <Disclosure p={p} entry={entry} set={v => facts(intel.map((old, j) => (j === i ? v : old)))} />
            {typeof entry !== 'string' && (
              <div className="ps-description" role="status">
                {preview(p, entry, language)}
              </div>
            )}
          </div>
          <button aria-label={t('Remove') + ' #' + (i + 1)} onClick={() => facts(intel.filter((_, j) => j !== i))}>
            <Icon name="delete" />
          </button>
        </div>
      ))}
      <div className="ps-buttons">
        {(['Zone', 'Notes'] as const).map(kind => {
          const label = '＋ ' + t(kind)
          return intel.length >= puzzleIntelLimit
            ? <DisabledButton key={kind} label={label} reason={display(t('Starting position') + ' · ' + t('Limit') + ' ' + puzzleIntelLimit)}>
                {label}
              </DisabledButton>
            : <button key={kind} onClick={() => facts([...intel, kind === 'Zone' ? { zone: 'rd', show: 'count' } : ''])}>
                {label}
              </button>
        })}
      </div>
      <h3>{t('Hints and explanation (optional)')}</h3>
      <div className="ps-row ps-hints">
        {p.hints.map((hint, i) => (
          <label key={i}>
            {t('Hint')} {i + 1}
            <textarea
              rows={3}
              maxLength={2000}
              value={hint}
              onChange={e => {
                const hints: [string, string] = [...p.hints]
                hints[i] = e.target.value
                change({ ...p, hints })
              }}
            />
          </label>
        ))}
      </div>
      <label>
        {t('Explanation after solving')}
        <textarea
          rows={3}
          value={p.insight}
          maxLength={2000}
          onChange={e => change({ ...p, insight: e.target.value })}
        />
      </label>
    </section>
  )
}
