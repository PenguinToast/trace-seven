import { memo, useId, useMemo, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { banLists, cardLegality, cardRestrictions, cards, fixedList, formatId, formatRestrictions, formatSpec, setNames, usesLists, type Card } from '../catalog.ts'
import { historyList, historyPool, historyPools, type HistoryFamily } from '../formatHistory.ts'
import { chosenFormat, latest, tournamentFamilies, type RuleChoice } from '../ruleChoice.ts'
import { english, type Message } from '../engine/messages.ts'
import { sides } from '../protocol.ts'
import { editionLabel, familyLabel, formatLabel, listLabel, poolLabel } from './formatLabel.ts'
import { catalogKey } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'
import { useLanguage } from './i18n/language.tsx'
import { Glyph } from './icons.tsx'
import { useDropdown } from './useDropdown.ts'
import { Select } from './Select.tsx'
import type { DeckSeat } from './deckDraft.ts'
import { sideName } from './playerName.ts'
import { Details, Modal } from './shared.tsx'
import { LessonContent } from './table/LessonText.tsx'
import { Readout } from './table/Readout.tsx'
import './formats.css'

const poolsFor = (family: HistoryFamily) => historyPools.filter(pool => pool.family === family)
export const points = (format: string) => format === 'starter' ? '6 agenda points' : '7 agenda points'

const guides = {
  starter: 'Learn with two short, preset System Gateway decks. The first to 6 agenda points wins.',
  boosted: 'Add the System Gateway boosters to the First game decks. Both decks are preset. Play to 7 agenda points.',
} as const
const listKinds = { ban: 'Ban list', balance: 'Balance update', points: 'Points list',
  mwl: 'Restrictions', sunset: 'Restrictions', other: 'Restrictions' } as const

export function DeckRule({ rule }: { rule: Message }) {
  const { translate } = useLanguage()
  return <LessonContent source={english(rule)}>{translate(rule)}</LessonContent>
}

// The same visible value wraps in both the native and customizable select.
// The select still owns focus, keyboard navigation, and the platform picker.
function Field({ label, text, value, change, children, name }: {
  label: string; text: string; value: string; name: string
  change: (value: string) => void; children: ReactNode
}) {
  return <label className="formatField" data-field={name}>
    <span>{label}</span>
    <span className="formatValue">
      <Select autoFocus={name === 'family'} aria-label={label} value={value}
        onChange={e => change(e.target.value)}>{children}</Select>
      <span aria-hidden="true">{text}</span>
    </span>
  </label>
}

const PoolOptions = memo(function PoolOptions({ family }: { family: HistoryFamily }) {
  const { t } = useLanguage()
  const pools = poolsFor(family)
  return [...new Set(pools.map(pool => pool.date.slice(0, 4)))].map(year =>
    <optgroup label={year} key={year}>{pools.filter(p => p.date.startsWith(year)).map(pool =>
      <option key={pool.id} value={pool.id}>{poolLabel(pool, t)}</option>)}</optgroup>)
})

type EditionFields = {
  format: string | null
  allowOwn?: boolean
  onChange: (format: string | null) => void
  includeFixed?: boolean
  original?: string
}

function OtherRules({ format, original, includeFixed, allowOwn, onChange }: EditionFields) {
  const { t } = useLanguage()
  const spec = format ? formatSpec(format) : undefined
  const family = spec?.pool.family ?? format
  // Keep an existing boxed deck's exact pool available while editing it.
  const box = [format, original].find(id => id === 'system_gateway' || id === 'core')
  const presets = Object.keys(guides).filter(k => includeFixed || k === format || k === original)
  function options(keys: readonly string[]) {
    return keys.map(key => <option key={key} value={key}>{familyLabel(key, t)}</option>)
  }
  const pool = spec?.pool
  const list = spec?.list
  const lists = pool?.lists.filter(Boolean).map(id => historyList(id)!) ?? []
  const kind = lists.length && lists.every(v => v.kind === lists[0].kind) ? listKinds[lists[0].kind] : 'Restrictions'
  const free = t('No list') + (pool && !pool.lists.includes('') ? ' · ' + t('Custom') : '')
  return <div className="formatFields">
    <div className="formatGrid" data-pool={!!pool || undefined}>
      <Field name="family" label={t('Format')} value={family ?? 'own'}
        text={family ? familyLabel(family, t) : t('Each deck’s own format')}
        change={key => {
          const tournament = tournamentFamilies.find(f => f === key)
          onChange(tournament ? latest(tournament) : key === 'own' ? null : key)
        }}>
        {options(tournamentFamilies)}
        {allowOwn && <option value="own">{t('Each deck’s own format')}</option>}
        {box && options([box])}
        {presets.length > 0 && <optgroup label={t('Preset decks')}>{options(presets)}</optgroup>}
      </Field>
      {pool && <>
        <Field name="pool" label={t(pool.family === 'eternal' ? 'Through' : 'Card pool') + ' · ' + pool.date.slice(0, 4)}
          value={pool.id} text={poolLabel(pool, t)} change={id => {
            const next = historyPool(id)!
            onChange(formatId(next, next.list))
          }}>
          <PoolOptions family={pool.family} />
        </Field>
        {lists.length ? <Field name="list" label={t(kind)} value={list?.id ?? ''}
          text={list ? listLabel(list, t) : free}
          change={id => onChange(formatId(pool, id))}>
          {lists.map(v => <option key={v.id} value={v.id}>{listLabel(v, t)}</option>)}
          <option value="">{free}</option>
        </Field> : usesLists(pool) && <div className="formatField" data-field="list">
          <span>{t('Restrictions')}</span><span className="formatNone">{t('No list')}</span>
        </div>}
      </>}
      {format && <FormatInfo format={format} />}
    </div>
  </div>
}

type Picker = Pick<EditionFields, 'original' | 'includeFixed'> & (
  | { choice: RuleChoice; onChange: (next: RuleChoice) => void; allowOwn?: false }
  | { choice: RuleChoice | null; onChange: (next: RuleChoice | null) => void; allowOwn: true }
)

export function FormatPicker(props: Picker) {
  const { t } = useLanguage()
  const label = useId()
  const dropdown = useDropdown()
  // Undefined closes the editor. Null is Skirmish's per-deck selection.
  const [draft, edit] = useState<string | null>()
  const { choice, original } = props
  const format = choice && chosenFormat(choice)
  const spec = format ? formatSpec(format) : undefined
  const mode = !choice ? 'own' : original ? 'exact' : 'current' in choice ? 'current' : 'custom'
  const name = format ? familyLabel(spec?.pool.family ?? format, t) : t('Each deck’s own format')
  const status = !format ? '' : fixedList(format) ? t('Preset decks') : mode === 'current' ? t('Current rules') : t('Pinned')
  const other = t('Other rules')
  const cancel = () => edit(undefined)
  return <div className="formatFields">
    <span id={label} className="formatCaption">{t('Format')}</span>
    <div className="formatSummary">
      <button type="button" className="formatTrigger" data-mode={mode} {...dropdown.trigger}
        onPointerDown={e => {
          // A tap after keyboard selection can transfer :focus-visible to
          // the selected row and open its tooltip over the other options.
          if (e.isPrimary && e.button === 0 && e.currentTarget.matches(':focus-visible')) e.currentTarget.blur()
        }}
        aria-labelledby={label + ' ' + label + '-value'}>
        <span id={label + '-value'}><strong>{name}</strong>{status && <span className="formatStatus"><span aria-hidden="true"> · </span>{status}</span>}
          {spec && <span className="formatVersion">{editionLabel(spec, t)}</span>}
        </span><Glyph name="chevron" />
      </button>
      {format && <FormatInfo format={format} />}
    </div>
    {dropdown.open && <div className="formatMenu" {...dropdown.menu} aria-labelledby={label}>
      <CurrentFormats selected={mode === 'current' ? spec?.pool.family : undefined}
        choose={current => { dropdown.close(); props.onChange({ current }) }} />
      <button type="button" className="formatOther" role="menuitem" tabIndex={-1} aria-haspopup="dialog"
        aria-current={mode !== 'current' || undefined}
        onClick={() => { dropdown.close(); edit(format) }}>
        <Glyph name={mode === 'current' ? 'settings' : 'check'} />
        <span>{other}{mode !== 'current' &&
          <span className="formatVersion">{name}{spec && ' · ' + status}</span>}</span><Glyph name="chevron" />
      </button>
    </div>}
    {draft !== undefined && createPortal(<Modal label={other} close={cancel}>
      <div className="formatAdvanced">
        <h2>{other}</h2>
        <OtherRules format={draft} original={original} includeFixed={props.includeFixed} allowOwn={props.allowOwn} onChange={edit} />
        <div className="formatActions">
          <button type="button" className="formatCancel" onClick={cancel}>{t('Cancel')}</button>
          <button type="button" className="primary" onClick={() => {
            if (draft !== null) props.onChange({ exact: draft })
            else if (props.allowOwn) props.onChange(null)
            cancel()
          }}>
            {t(original || !draft || fixedList(draft) ? 'Apply changes' : 'Pin these rules')}
          </button>
        </div>
      </div>
    </Modal>, document.body)}
  </div>
}

const currentFormats = tournamentFamilies.map(f => formatSpec(latest(f))!)
const formatHelp = {
  standard: 'The main tournament format. Older sets rotate out as new ones arrive.',
  startup: 'A smaller rotating card pool built around System Gateway and recent releases.',
  eternal: 'Sets never rotate out. A points limit restricts how many powerful cards you can combine.',
  reboot: 'Early Fantasy Flight sets with rebalanced cards and new community releases. There is no ban list.',
} as const satisfies Record<HistoryFamily, string>

const formatIntro = {
  standard: 'Standard is the main tournament format. When a set rotates out, you can still use a card from it if another set in the pool includes that card.',
  startup: 'Startup has a smaller card pool than Standard. System Gateway and Elevation stay in the pool as newer releases rotate in and out.',
  eternal: 'Eternal combines Fantasy Flight and Null Signal Games cards. Sets never rotate out, so you can build with cards that have left Standard.',
  reboot: 'Reboot covers the original Core Set through Data and Destiny and adds new community sets. When a card has been rebalanced, only its Reboot version is legal.',
} as const satisfies Record<HistoryFamily, string>

function CurrentFormats({ selected, choose }: { selected?: HistoryFamily; choose: (family: HistoryFamily) => void }) {
  const { t } = useLanguage()
  const heading = useId()
  return <>
    <div className="formatHeading" id={heading}><strong>{t('Current formats')}</strong></div>
    <div className="formatOptions" role="group" aria-labelledby={heading}>
      {currentFormats.map(({ pool, list }) => <Readout key={pool.family} data-family={pool.family}
        label={familyLabel(pool.family, t)} localizedLabel help={formatHelp[pool.family]}
        role="menuitemradio" tabIndex={-1} aria-checked={selected === pool.family}
        aria-label={undefined} aria-haspopup={false} open={() => choose(pool.family)}>
        <span className="formatCheck">{selected === pool.family && <Glyph name="check" />}</span>
        <strong>{familyLabel(pool.family, t)}</strong>
        <span className="formatVersion">{poolLabel(pool, t)}
          {usesLists(pool) && <> · {list && t(listKinds[list.kind]) + ' '}{listLabel(list, t)}</>}
        </span>
      </Readout>)}
    </div>
  </>
}

export function FormatLabel({ format }: { format: string }) {
  return <FormatInfo format={format} labelled />
}

export function SeatEdition({ seat }: { seat: DeckSeat }) {
  const { t } = useLanguage()
  return <div className={'seatEdition ' + seat.side}>
    <b>{t(sideName(seat.side))}</b>
    <FormatLabel format={seat.format} />
  </div>
}

function FormatInfo({ format, labelled }: { format: string; labelled?: boolean }) {
  const { t } = useLanguage()
  const [open, show] = useState(false)
  const label = formatLabel(format, t)
  const title = t('Format') + ' · ' + label
  return <>
    <button type="button" className={'bare ' + (labelled ? 'formatLabel' : 'formatInfo')} aria-label={title}
      aria-haspopup="dialog" title={title} onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      {labelled && <span>{label}</span>}<Glyph name="info" />
    </button>
    {open && createPortal(<Modal label={title} close={() => show(false)} wide>
      <FormatDetails format={format} />
    </Modal>, document.body)}
  </>
}

export function LegalityBadge({ card, format }: { card: Card; format: string }) {
  const { t, translate } = useLanguage()
  if (fixedList(format)) return null
  const status = cardLegality(card, format)
  const caption = status === 'legal' ? cardRestrictions(card, format).map(translate).join(' · ')
    : t(status === 'banned' ? 'Banned' : 'Outside pool')
  return caption ? <small className={'legality ' + status}>{caption}</small> : null
}

function FormatLink({ href, children }: { href: string; children: ReactNode }) {
  return <a className="formatLink" href={href} target="_blank" rel="noreferrer">
    {children}<Glyph name="launch" />
  </a>
}

function FormatDetails({ format }: { format: string }) {
  const { t, locale, title, quantity } = useLanguage()
  const [detail, pick] = useState<Card>()
  const spec = formatSpec(format)
  const list = spec?.list
  const sets = spec?.pool.sets ?? (format === 'core' ? ['system_gateway', 'elevation'] : ['system_gateway'])
  const heading = familyLabel(spec?.pool.family ?? format, t)
  const { count, banned, other } = useMemo(() => {
    let count = 0
    const banned: Card[] = [], other: Card[] = []
    const order = new Intl.Collator(locale)
    const byName = (a: Card, b: Card) => order.compare(title(a), title(b))
    for (const c of Object.values(cards)) {
      const status = cardLegality(c, format)
      if (status === 'banned') banned.push(c)
      if (status === 'legal') {
        count++
        if (cardRestrictions(c, format).length) other.push(c)
      }
    }
    return { count, banned: banned.sort(byName), other: other.sort(byName) }
  }, [format, locale, title])
  function group(group: Card[], heading: string, effects: boolean) {
    if (!group.length) return null
    return <details className="formatCards">
      <summary className="formatDisclosure">
        <span>{heading}</span>
        <span className="formatMeta">{quantity(group.length, 'card')}</span>
        <Glyph name="chevron" />
      </summary>
      <div className="ban-sides">
        {sides.map(side => {
          const rows = group.filter(c => c.side === side)
          return rows.length > 0 && <div key={side} className={side}>
            <small>{t(side === 'corp' ? 'Corp' : 'Runner')} · {rows.length}</small>
            {rows.map(card => <button key={card.id} data-preview={card.art} onClick={() => pick(card)}>
              <span>{title(card)}{effects && <LegalityBadge card={card} format={format} />}</span>
            </button>)}
          </div>
        })}
      </div>
    </details>
  }
  const date = (iso: string) => display(new Date(iso).toLocaleDateString(locale, { dateStyle: 'medium', timeZone: 'UTC' }))
  const source = banLists[format]?.source ?? (list?.id === 'eternal_points_list_26_03'
    ? 'https://nullsignal.games/blog/eternal-point-list-update-26-03/' : undefined)
  if (format === 'starter' || format === 'boosted') return <><h2>{heading}</h2><p>{t(guides[format])}</p></>
  const family = spec?.pool.family
  return <div className="formatDetails">
    <div className="formatIntro">
      <div className="formatDetailHeading">
        <h2>{heading}</h2>
        {family && (family === 'reboot'
          ? <FormatLink href="https://sites.google.com/view/netrunner-reboot-project/">{t('Netrunner Reboot Project')}</FormatLink>
          : <FormatLink href="https://nullsignal.games/players/supported-formats/">{t('NSG format guide')}</FormatLink>)}
      </div>
      {family && <p>{t(family === 'startup' && !sets.includes('elevation') ? formatHelp.startup : formatIntro[family])}</p>}
      {family === 'reboot' && <p>{t('There is no ban list. When rulings differ, Trace Seven follows Null Signal Games rules.')}</p>}
    </div>
    <details className="formatSets">
      <summary className="formatDisclosure">
        <Glyph name="deck" />
        <span className="formatPool">
          {spec && <strong>{poolLabel(spec.pool, t)}</strong>}
          <span className="formatMeta">{t('Sets')} ({sets.length}) · {quantity(count, 'card')}</span>
        </span>
        <Glyph name="chevron" />
      </summary>
      {spec && <p>{t(spec.pool.family === 'eternal' ? 'No rotation' : 'Card pool')} · {date(spec.pool.date)}</p>}
      <ul>{sets.map(id => <li key={id}>{t(catalogKey(setNames[id] ?? id))}</li>)}</ul>
    </details>
    {spec && spec.pool !== poolsFor(spec.pool.family)[0] && <p>{t('Historical pools use current card text and gameplay rules.')}</p>}
    {list ? <section className="formatList">
      <div className="formatDetailHeading">
        <div>
          <h3>{t(listKinds[list.kind])} · {listLabel(list, t)}</h3>
          <span className="formatMeta">{t('Effective {date}', { date: date(list.date) })}</span>
        </div>
        {source && <FormatLink href={source}>{t('NSG update')}</FormatLink>}
      </div>
      {formatRestrictions(format).map(rule => <p key={rule.key}><DeckRule rule={rule} /></p>)}
      {group(other, t('Restrictions'), true)}
      {group(banned, t('Banned'), false)}
    </section> : (!spec || usesLists(spec.pool)) && <p>{t('No extra restrictions')}</p>}
    {detail && <Modal close={() => pick(undefined)} label={title(detail)} wide>
      <Details card={detail}><LegalityBadge card={detail} format={format} /></Details>
    </Modal>}
  </div>
}
