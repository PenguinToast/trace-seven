import { cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { useState } from 'react'
import { createPortal } from 'react-dom'
import { SetupHelp } from './SetupHelp.tsx'
import { cards } from '../../catalog.ts'
import type { ConditionEvaluation } from '../../puzzles/author.ts'
import { idOf, isDeck, isId, onTable, setupZones, slots, zoneNames, zoneTitle } from '../../puzzles/editorZones.ts'
import { pilePositions } from '../../puzzles/locations.ts'
import { hostRule } from '../../puzzles/hosting.ts'
import { puzzleCounters, puzzleHostDepth, type PuzzleHost, type Puzzle, type PuzzleCondition, type PuzzleCounter, type PuzzleZone } from '../../puzzles/types.ts'
import type { Face, View } from '../../types.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { Select } from '../Select.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'
import { Icon, Modal } from '../shared.tsx'
import { CardPicker } from './CardPicker.tsx'
import { counterNames, zoneLabel } from './zoneLabels.ts'
import './settings.css'
import './conditions.css'

type Rule = Exclude<PuzzleCondition, { all: unknown } | { any: unknown }>
type Stat = Extract<Rule, { resource: string }>
type Zone = Extract<Rule, { zone: string }>
type Props = {
  puzzle: Puzzle
  board?: View
  condition?: PuzzleCondition
  evaluation?: ConditionEvaluation
  onChange: (condition?: PuzzleCondition) => void
}

const stats = { credits: 'Credits', clicks: 'Clicks', tags: 'Tags' } as const
const operators = { equals: '=', atLeast: '≥', atMost: '≤' }

const zoneKey = (rule: Zone) => rule.zone + (rule.server ? '.' + rule.server : '')
const supportsCounters = (z: string) => onTable(z) || z.endsWith('Scored')
const operator = (r: Rule) => 'equals' in r ? 'equals' : 'atLeast' in r ? 'atLeast' : 'atMost'
const amount = (r: Rule) => 'equals' in r ? r.equals : 'atLeast' in r ? r.atLeast : r.atMost
const defaultRule = (): Zone => ({ zone: 'rig', atLeast: 1 })

function presence(rule: Rule) {
  if ('zone' in rule && !rule.counter) {
    if ('atLeast' in rule && rule.atLeast === 1) return 'Present'
    if ('equals' in rule && rule.equals === 0) return 'Absent'
  }
}

function compare(rule: Rule, op: string, n: number): Rule {
  const { equals, atLeast, atMost, ...measure } = rule as Rule &
    { equals?: number; atLeast?: number; atMost?: number }
  return { ...measure, ...(op === 'equals' ? { equals: n } : op === 'atLeast' ? { atLeast: n } : { atMost: n }) }
}

function size(c: PuzzleCondition): number {
  const children = 'all' in c ? c.all : 'any' in c ? c.any : []
  return 1 + children.reduce((n, item) => n + size(item), 0)
}

export function conditionSummary(c: PuzzleCondition, language: Language): string {
  let remaining = 3
  function describe(item: PuzzleCondition, nested: boolean): string {
    if (!('all' in item || 'any' in item)) {
      remaining--
      return ruleSummary(item, language)
    }
    const children = 'all' in item ? item.all : item.any
    if (children.length === 1) return describe(children[0], nested)
    const parts: string[] = []
    for (const child of children) {
      if (!remaining) {
        parts.push('…')
        break
      }
      parts.push(describe(child, true))
    }
    const joined = language.list(parts, 'all' in item ? 'conjunction' : 'disjunction')
    return nested ? '(' + joined + ')' : joined
  }
  const summary = describe(c, false)
  return summary.length <= 180 ? summary : summary.slice(0, 179).trimEnd() + '…'
}

function ruleSummary(c: Rule, language: Language) {
  const { t } = language
  const test = operators[operator(c)] + ' ' + amount(c)
  if ('resource' in c) return t(c.side === 'corp' ? 'Corp' : 'Runner') + ' · ' + t(stats[c.resource]) + ' ' + test
  const start = c.start ?? 1
  const range = !c.start && !c.count ? '' : ' #' + start +
    (c.count === 1 ? '' : c.count ? '–' + (start + c.count - 1) : '+')
  const parts = [zoneLabel(zoneKey(c), c.hosts ?? [], language) + (c.hosts?.length && range ? ' ›' : '') + range]
  if (c.card) parts.push(cardLabel(language.card(cards[c.card]).title))
  const shortcut = presence(c)
  parts.push(shortcut ? t(shortcut) : t(catalogKey(c.counter ? counterNames[c.counter] : 'Count')) + ' ' + test)
  return parts.join(' · ')
}

function NumberField({ label, value, slot, set, clear }: {
  label: string; value?: number; slot?: boolean; set: (value: number) => void; clear?: () => void
}) {
  const { t } = useLanguage()
  const min = slot ? 1 : 0, max = slot ? 1000 : 9999
  return <label>{slot && label}
    <input type="number" aria-label={label} inputMode="numeric" min={min} max={max} value={value ?? ''} placeholder={clear ? t('All') : undefined}
      onFocus={e => e.currentTarget.select()}
      onChange={e => {
        const n = e.currentTarget.valueAsNumber
        if (!e.currentTarget.value && !e.currentTarget.validity.badInput) clear?.()
        else if (Number.isInteger(n) && n >= min && n <= max) set(n)
      }} />
  </label>
}

function Choices<T extends string>({ label, value, options, symbols, set }: {
  label: string; value: T; options: Partial<Record<T, string>>; symbols?: Record<T, string>; set: (key: T) => void
}) {
  return <ChoiceGroup className="pc-choices" role="group" aria-label={label} value={value}>
    {(Object.keys(options) as T[]).map(key =>
      <button key={key} type="button" value={key} aria-pressed={key === value} aria-label={options[key]}
        title={symbols && options[key]} onClick={() => key !== value && set(key)}>
        {symbols && <b aria-hidden="true">{symbols[key]}</b>}<span>{options[key]}</span>
      </button>)}
  </ChoiceGroup>
}

// Match the position at the decision, including hosts moved since setup.
function liveHosts(board?: View) {
  const paths = new Map<string, PuzzleHost[]>()
  function visit(key: string, pile: Face[]) {
    for (const { face, path } of pilePositions(pile)) {
      if (face.hosted?.length && path.length <= puzzleHostDepth)
        paths.set([key, ...path.map(h => h.position)].join('/'), path)
    }
  }
  if (board) {
    visit('rig', board.rig)
    for (const site of board.servers) {
      visit('ice.' + site.id, site.ice)
      visit('root.' + site.id, site.root)
    }
  }
  return paths
}

function CardFilter({ puzzle, id, hosts, set }: {
  puzzle: Puzzle; id?: string; hosts?: ReadonlySet<string>; set: (card?: string) => void
}) {
  const language = useLanguage(), { t } = language
  const art = useCardArt()
  const [picking, pick] = useState(false)
  const card = id && cards[id]
  const any = t(hosts ? 'Any host' : 'Any card')
  const title = card ? cardLabel(language.card(card).title) : any
  return <>
    <button type="button" className="ps-choose" aria-haspopup="dialog" aria-label={title} onClick={() => pick(true)}>
      {card && <img src={art(card.art)} alt="" />}
      <span>{title}</span>
      <Icon name="search" />
    </button>
    {picking && createPortal(
      <Modal label={t('Choose a card')} close={() => pick(false)}>
        <section className="pSettings">
          <CardPicker title={t('Choose a card')} value={id ?? ''} anyLabel={any}
            prioritized={new Set(setupZones(puzzle).flatMap(z => slots(puzzle, z).map(idOf)))}
            filter={c => c.type !== 'identity' && (!hosts || hosts.has(c.id) || !!hostRule({ id: c.id, rezzed: false }))}
            onBack={() => pick(false)} onChoose={id => { set(id || undefined); pick(false) }} />
        </section>
      </Modal>, document.body)}
  </>
}

function ZoneFields({ puzzle, board, rule, set }: Pick<Props, 'puzzle' | 'board'> & { rule: Zone; set: (rule: Rule) => void }) {
  const language = useLanguage(), { t } = language
  const selected = zoneKey(rule)
  const zones = new Set(zoneNames(puzzle).filter(z => !isId(z)))
  for (const site of board?.servers ?? []) {
    zones.add('root.' + site.id)
    zones.add('ice.' + site.id)
  }
  zones.add(selected)
  const paths = liveHosts(board)
  // A played condition can attach to a card with no printed host ability.
  const livePrints = new Set([...paths.values()].flatMap(path => path.flatMap(h => h.id ? [h.id] : [])))
  const hosts = rule.hosts ?? []
  function setPath(next: PuzzleHost[], base = selected) {
    const [zone, server] = base.split('.')
    set({ ...rule, zone: zone as PuzzleZone, server, hosts: next.length ? next : undefined,
      ...(hosts.length !== next.length && { start: undefined, count: undefined }) })
  }
  const zone = <label>{t('Zone')}
    <Select aria-label={t('Zone')} value={selected} onChange={e => {
      const key = e.currentTarget.value
      setPath(paths.get(key) ?? [], key.split('/')[0])
    }}>
      {[...zones].filter(z => !rule.counter || supportsCounters(z)).map(z =>
        <option key={z} value={z}>{zoneTitle(z, t)}</option>)}
      {!!paths.size && <optgroup label={t('Hosted')}>
        {[...paths].map(([key, path]) =>
          <option key={key} value={key}>{zoneLabel(key.split('/')[0], path, language)}</option>)}
      </optgroup>}
    </Select>
  </label>
  return <>
    {!!hosts.length && zone}
    {hosts.map((host, i) => {
      const update = (patch: PuzzleHost) => setPath(hosts.map((h, j) => j === i ? { ...h, ...patch } : h))
      return <div key={i} className="pc-host">
        <label>{t('Host card')}{hosts.length > 1 && ' ' + (i + 1)}
          <CardFilter hosts={livePrints} puzzle={puzzle} id={host.id} set={id => update({ id })} />
        </label>
        <NumberField slot label={t('Host slot')} value={host.position}
          set={position => update({ position })} clear={() => update({ position: undefined })} />
        <button type="button" title={t('Remove host')} aria-label={t('Remove host')}
          onClick={() => setPath(hosts.slice(0, i))}><Icon name="delete" /></button>
        {!i && rule.zone === 'ice' && <span className="ps-muted">{t('Innermost first')}</span>}
      </div>
    })}
    <div className="pc-fields">
      {!hosts.length && zone}
      <label>{t(hosts.length ? 'Hosted card' : 'Card')}
        <CardFilter puzzle={puzzle} id={rule.card} set={card => set({ ...rule, card })} />
      </label>
      {rule.counter && <div className="pc-counter">
        <label>{t('Counter total')}
          <Select aria-label={t('Counter total')} value={rule.counter} onChange={e => set({ ...rule, counter: e.target.value as PuzzleCounter })}>
            {puzzleCounters.map(key => <option key={key} value={key}>{t(catalogKey(counterNames[key]))}</option>)}
          </Select>
        </label>
        <SetupHelp label={t('Counter total')} help={t('Counters add up across matching cards. If none match, the total is zero.')} />
      </div>}
    </div>
  </>
}

function Slots({ rule, set }: { rule: Zone; set: (rule: Rule) => void }) {
  const { t } = useLanguage()
  const range = rule.count !== undefined || rule.start !== undefined
  return <div className="pc-slots">
    {onTable(zoneKey(rule)) && (rule.hosts?.length ?? 0) < puzzleHostDepth &&
      <button type="button" onClick={() =>
        set({ ...rule, hosts: [...(rule.hosts ?? []), {}], start: undefined, count: undefined })
      }><Icon name="plus" />{t('Add host')}</button>}
    <button type="button" aria-pressed={range} onClick={() => {
      const n = range ? undefined : 1
      set({ ...rule, start: n, count: n })
    }}><Icon name={range ? 'check' : 'plus'} />{t('Specific slots')}</button>
    {range && <div className="pc-range">
      <NumberField label={t('First slot')} value={rule.start ?? 1} slot set={start => set({ ...rule, start })} />
      <NumberField label={t('Cards')} value={rule.count} slot set={count => set({ ...rule, count })}
        clear={() => set({ ...rule, start: rule.start ?? 1, count: undefined })} />
      {!rule.hosts?.length && (rule.zone === 'ice' || isDeck(rule.zone)) &&
        <span>{t(rule.zone === 'ice' ? 'Innermost first' : 'Top to bottom')}</span>}
    </div>}
  </div>
}

function StatFields({ rule, set }: { rule: Stat; set: (rule: Rule) => void }) {
  const { t, list } = useLanguage()
  return <div className="pc-stat">
    <Choices label={list([t('Runner'), t('Corp')], 'disjunction')} value={rule.side} options={{ runner: t('Runner'), corp: t('Corp') }}
      set={side => set({ ...rule, side, resource: side === 'corp' && rule.resource === 'tags' ? 'credits' : rule.resource })} />
    <Choices label={t('Player stat')} value={rule.resource}
      options={{ credits: t('Credits'), clicks: t('Clicks'), ...(rule.side === 'runner' && { tags: t('Tags') }) }}
      set={resource => set({ ...rule, resource })} />
  </div>
}

function Result({ evaluation }: Pick<Props, 'evaluation'>) {
  const { t } = useLanguage()
  if (!evaluation) return null
  const { matches, children } = evaluation
  const value = children ? '' : evaluation.value ?? '—'
  return <span className="pc-result" role="status" data-match={matches}>
    {t('On this board')}{value !== '' && ' · ' + value} · {t(matches ? 'Matches' : 'Does not match')}
  </span>
}

function RuleEditor({ puzzle, board, condition: r, evaluation, onChange }: Props & { condition: Rule }) {
  const { t } = useLanguage()
  const [numeric, showNumber] = useState(false)
  const type = 'resource' in r ? 'stat' : r.counter ? 'counter' : 'cards'
  const shortcut = !numeric && presence(r)
  return <div className="pc-rule">
    <div className="pc-top">
      <Choices label={t('Condition')} value={type}
        options={{ cards: t('Card'), counter: t('Counter'), stat: t('Player stat') }} set={key => {
          showNumber(false)
          if (key === 'stat') return onChange({ side: puzzle.side, resource: 'credits', atLeast: 1 })
          const zone = 'zone' in r && (key === 'cards' || supportsCounters(zoneKey(r))) ? r : defaultRule()
          onChange({ ...zone, counter: key === 'cards' ? undefined : (zone.zone === 'rig' || zone.hosts?.length) ? 'virus' : 'advancement' })
        }} />
      <button type="button" aria-label={t('Remove')} onClick={() => onChange()}><Icon name="delete" /></button>
    </div>
    {'zone' in r ? <ZoneFields puzzle={puzzle} board={board} rule={r} set={onChange} />
      : <StatFields rule={r} set={onChange} />}
    <div className="pc-test">
      {type === 'cards' && <Choices label={t('Cards in zone')} value={shortcut || 'count'}
        options={{ Present: t('Present'), Absent: t('Absent'), count: t('Count') }}
        set={key => {
          showNumber(key === 'count')
          if (key !== 'count') onChange(key === 'Present' ? compare(r, 'atLeast', 1) : compare(r, 'equals', 0))
        }} />}
      {!shortcut && <div className="pc-number">
        <Choices label={t('Count')} value={operator(r)} symbols={operators}
          options={{ equals: t('Exactly'), atLeast: t('At least'), atMost: t('At most') }}
          set={key => { showNumber(true); onChange(compare(r, key, amount(r))) }} />
        <NumberField label={t('Count')} value={amount(r)} set={n => {
          showNumber(true)
          onChange(compare(r, operator(r), n))
        }} />
      </div>}
    </div>
    <div className="pc-foot">
      {'zone' in r && <Slots rule={r} set={onChange} />}
      <Result evaluation={evaluation} />
    </div>
  </div>
}

function Node({ depth, room, ...props }: Props & { depth: number; room: number }) {
  const { t } = useLanguage()
  const { condition: c, onChange } = props
  const add = (fn: () => void, group = false) =>
    <button type="button" onClick={fn}><Icon name="plus" />{t(group ? 'Add group' : 'Add condition')}</button>
  if (!c) return <div className="pc-actions">{add(() => onChange(defaultRule()))}</div>
  if (!('all' in c || 'any' in c)) return <>
    <RuleEditor {...props} condition={c} />
    {!depth && <div className="pc-actions">
      {add(() => onChange({ all: [c, defaultRule()] }))}
      {add(() => onChange({ all: [c, { any: [defaultRule()] }] }), true)}
    </div>}
  </>
  const items = 'all' in c ? c.all : c.any
  const update = (next: PuzzleCondition[]) => onChange(!next.length ? undefined :
    'all' in c ? { all: next } : { any: next })
  return <div className="pc-group">
    <div className="pc-top">
      <Choices label={t('Condition')} value={'all' in c ? 'all' : 'any'}
        options={{ all: t('All conditions'), any: t('Any condition') }}
        set={key => onChange(key === 'all' ? { all: items } : { any: items })} />
      <button type="button" aria-label={t('Remove')} onClick={() => onChange()}><Icon name="delete" /></button>
    </div>
    <Result evaluation={props.evaluation} />
    {items.map((item, index) => <Node {...props} key={index} room={room} depth={depth + 1}
      condition={item} evaluation={props.evaluation?.children?.[index]} onChange={child => {
        const next = items.slice()
        if (child) next[index] = child
        else next.splice(index, 1)
        if (!child && next.length === 1) onChange(next[0])
        else update(next)
      }} />)}
    {room > 0 && items.length < 8 && <div className="pc-actions">
      {add(() => update([...items, defaultRule()]))}
      {depth < 3 && room >= 2 && add(() =>
        update([...items, 'all' in c ? { any: [defaultRule()] } : { all: [defaultRule()] }]), true)}
    </div>}
  </div>
}

export function ConditionEditor(props: Props) {
  return <div className="pSettings pc-editor">
    <Node {...props} depth={0} room={64 - (props.condition ? size(props.condition) : 0)} />
  </div>
}
