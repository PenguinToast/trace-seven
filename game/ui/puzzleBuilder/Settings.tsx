import { useId, useLayoutEffect, useRef, useState } from 'react'
import { Select } from '../Select.tsx'
import { CardPicker } from './CardPicker.tsx'
import { cards, type Card } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { levels } from '../puzzleLibrary.ts'
import type { Language } from '../i18n/translator.ts'
import { puzzleIntelFacts } from '../../puzzles/intel.ts'
import { puzzleIntelRow, puzzleGoalMessage } from '../../puzzles/messages.ts'
import type { Puzzle, PuzzleZone, PuzzleIntel } from '../../puzzles/types.ts'
import { Icon } from '../icons.tsx'
import { idOf, slots, siteNames, siteTitle, zoneTitle, zoneNames } from '../../puzzles/editorZones.ts'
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
  const update = (patch: Partial<Puzzle>) => change({ ...p, ...patch })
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
    update({ side, target })
  }
  const sites = new Set(siteNames(p))
  if ('server' in objective && objective.server) sites.add(objective.server)
  const inPlay = new Set(zoneNames(p).flatMap(z => slots(p, z).map(idOf)))
  const target =
    objective.kind === 'score' || objective.kind === 'steal' || objective.kind === 'trash' ? objective : undefined
  const allowed = (c: Card) =>
    objective.kind === 'trash'
      ? c.side !== p.side && !['identity', 'operation', 'event'].includes(c.type)
      : c.type === 'agenda'
  const anyLabel = t(objective.kind === 'trash' ? 'Any installed opponent card' : 'Any agenda')
  const [picker, open] = useState<CardField>()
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
    const value = card ? language.card(card).title : anyLabel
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
  return (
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
          {t('Turn limit')}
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
      <div className="ps-row ps-stats">
        {amount(t('Clicks'), p.clicks, 0, 12, clicks => update({ clicks }))}
        {amount(t('Corp') + ' · ' + t('Credits'), p.corp.credits, 0, 999, credits =>
          update({ corp: { ...p.corp, credits } })
        )}
        {amount(t('Runner') + ' · ' + t('Credits'), p.runner.credits, 0, 999, credits =>
          update({ runner: { ...p.runner, credits } })
        )}
        {amount(t('Tags'), p.runner.tags ?? 0, 0, 99, tags => update({ runner: { ...p.runner, tags } }))}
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
  )
}

const getZone = (z: string) => {
  const [zone, server] = z.split('.')
  return { zone: zone as PuzzleZone, ...(server ? { server } : {}) }
}
function preview(p: Puzzle, entry: PuzzleIntel, { translate, t }: Language) {
  try {
    if (typeof entry === 'object' && 'zone' in entry) {
      const size = slots(p, entry.zone + (entry.server ? '.' + entry.server : '')).length
      if (entry.server && !siteNames(p).includes(entry.server)) throw Error()
      if ((entry.start ?? 1) > Math.max(1, size) || (entry.start ?? 1) - 1 + (entry.count ?? 0) > size) throw Error()
    }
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
  const { t } = useLanguage()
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
  if (!('zone' in entry) || entry.counter) return null
  const zone = entry.zone + (entry.server ? '.' + entry.server : '')
  const size = slots(p, zone).length
  const order = entry.zone === 'ice' || ['rd', 'stack'].includes(entry.zone)
  const show = entry.show ?? 'cards'
  const range = entry.start !== undefined || entry.count !== undefined
  const base = { ...getZone(zone), show }
  const start = entry.start ?? 1
  const zones = zoneNames(p).filter(z => !z.endsWith('Id'))
  const available = Math.max(0, size - start + 1)
  // Keep the original selection visible if a card or server was removed.
  // Silently displaying the first option could disclose the wrong pile.
  return (
    <div className="ps-factChoices">
      <Select aria-label={t('Zone')} value={zone} onChange={e => set({ ...getZone(e.target.value), show: 'count' })}>
        {!zones.includes(zone) && (
          <option value={zone} disabled>
            {zoneTitle(zone, t)}
          </option>
        )}
        {zones.map(z => (
          <option value={z} key={z}>
            {zoneTitle(z, t)}
          </option>
        ))}
      </Select>
      <Select
        aria-label={t('Show')}
        value={!order && show === 'contents' ? 'cards' : show}
        onChange={e => set({ ...entry, show: e.target.value as typeof show })}
      >
        <option value="count">{t('Count')}</option>
        <option value="types">{t('Card type')}</option>
        <option value="cards">{t(order ? 'Names & order' : 'Card names')}</option>
        {order && <option value="contents">{t('Card names')}</option>}
      </Select>
      <Select
        aria-label={t('Cards')}
        value={range ? 'some' : 'all'}
        onChange={e => set(e.target.value === 'some' ? { ...base, start: 1, count: 1 } : base)}
      >
        <option value="all">{t('Whole zone')}</option>
        {(range || size > 0) && <option value="some">{t('Specific slots')}</option>}
      </Select>
      {range && (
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
                <option disabled value={start}>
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
                <option disabled value={entry.count}>
                  {entry.count}
                </option>
              )}
            </Select>
          </label>
          {order && <span className="ps-muted">{t(entry.zone === 'ice' ? 'Innermost first' : 'Top to bottom')}</span>}
        </div>
      )}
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
      <h3>{t('Starting position')}</h3>
      <div className="ps-muted">{t('These facts stay visible as the solver plays.')}</div>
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
        <button disabled={intel.length >= 24} onClick={() => facts([...intel, { zone: 'rd', show: 'count' }])}>
          ＋ {t('Zone')}
        </button>
        <button disabled={intel.length >= 24} onClick={() => facts([...intel, ''])}>
          ＋ {t('Notes')}
        </button>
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
