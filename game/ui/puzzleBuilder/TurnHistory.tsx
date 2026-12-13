import { cards } from '../../catalog.ts'
import { centralIds } from '../../engine/state.ts'
import { installedZone, isId, replaceZone, setupZones, siteNames, siteTitle, slots } from '../../puzzles/editorZones.ts'
import { actionHistory, countActions, otherActions, turnHistory } from '../../puzzles/turnHistory.ts'
import { openingSerial, openingSide, type Puzzle } from '../../puzzles/types.ts'
import { turnStamps } from '../../registry.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Icon } from '../icons.tsx'
import { Select } from '../Select.tsx'
import { useZoneLabel } from './zoneLabels.ts'

type Item = { key: string; label: string; count?: number; once?: boolean; set: (n: number) => void }

function Facts({ name, items, once }: { name: string; items: Item[]; once?: boolean }) {
  const { t } = useLanguage()
  if (!items.length) return null
  return <section aria-label={name}>
    <label>{name}
      <Select aria-label={name} value="" disabled={items.every(item => !!item.count)}
        onChange={e => items.find(i => i.key === e.target.value)?.set(1)}>
        <option value="" disabled>＋ {t('Add')}</option>
        {items.filter(i => !i.count).map(i => <option value={i.key} key={i.key}>{i.label}</option>)}
      </Select>
    </label>
    {items.filter(i => i.count).map(i => <div key={i.key} className="ps-historyRow">
      <span>{i.label}</span>
      {!once && !i.once && <input type="number" aria-label={i.label} min={1} max={99} value={i.count}
        onFocus={e => e.target.select()} onChange={e => {
          const n = e.target.valueAsNumber
          if (Number.isInteger(n) && n > 0 && n <= 99) i.set(n)
        }} />}
      <button aria-label={t('Remove') + ' · ' + i.label} onClick={() => i.set(0)}><Icon name="delete" /></button>
    </div>)}
  </section>
}

export function TurnHistory({ puzzle: p, change }: { puzzle: Puzzle; change: (p: Puzzle) => void }) {
  const { t, card } = useLanguage()
  const zoneLabel = useZoneLabel(p)
  const flags = p.flags ?? {}
  const other = otherActions(flags)
  const apply = (flags: Record<string, number>) =>
    change({ ...p, flags: Object.keys(flags).length ? flags : undefined })
  const fact = ({ key, label, detail, server, once }: typeof actionHistory[number]): Item => ({
    key, once, label: [t(label), detail && t(detail), server && siteTitle(server, t)].filter(Boolean).join(' · '),
    count: flags[key],
    set(n) {
      const next = { ...flags }
      if (n) next[key] = n
      else delete next[key]
      if (actionHistory.some(f => f.key === key)) countActions(next, other)
      apply(next)
    },
  })
  const actions = actionHistory.filter(f => !f.side || f.side === openingSide(p) || flags[f.key]).map(fact)
  actions.push({ key: 'other', label: t('Other action'), count: other, set(n) {
    const next = { ...flags }
    countActions(next, n)
    apply(next)
  } })
  const sites = new Set(siteNames(p))
  for (const key of Object.keys(flags)) {
    const id = key.split(':')[1]
    if (id?.startsWith('remote')) sites.add(id)
  }
  const { current, previous } = turnHistory([...sites])
  const installed: Item[] = [], uses: Item[] = []
  const serial = openingSerial(p)
  for (const z of setupZones(p)) {
    const onBoard = installedZone(p, z)
    if (!onBoard && !isId(z) && !z.endsWith('Scored')) continue
    const pile = slots(p, z)
    pile.forEach((value, index) => {
      const slot = typeof value === 'string' ? { id: value } : value
      const key = z + '#' + index
      const label = card(cards[slot.id]).title + ' · ' + zoneLabel(z) + (pile.length > 1 ? ' #' + (index + 1) : '')
      function update(copy: typeof slot) {
        const next = pile.slice()
        next[index] = Object.keys(copy).length === 1 ? copy.id : copy
        change(replaceZone(p, z, next))
      }
      if (onBoard) installed.push({ key, label, count: +(slot.installed === serial), set(n) {
        const copy = { ...slot }
        if (n) copy.installed = serial
        else delete copy.installed
        update(copy)
      } })
      for (const { stamp, label: ability } of turnStamps[slot.id] ?? []) {
        uses.push({ key: key + ':' + stamp, label: label + ' · ' + t(ability),
          count: +(slot.marks?.[stamp] === serial), set(n) {
            const copy = { ...slot }, marks = { ...copy.marks }
            if (n) marks[stamp] = serial
            else delete marks[stamp]
            if (Object.keys(marks).length) copy.marks = marks
            else delete copy.marks
            update(copy)
          },
        })
      }
    })
  }
  const mark = centralIds.find(s => flags['mark:' + s]) ?? ''
  const events = current.map(fact), last = previous.map(fact)
  const count = [actions, events, last, installed, uses].flat().filter(i => i.count).length + Number(!!mark)
  return <details className="ps-history">
    <summary>{t('Turn history')}{count ? ' · ' + count : ''}</summary>
    <p className="ps-muted">{t('Set what happened before the puzzle starts. This won’t change the board or remaining clicks.')}</p>
    <div className="ps-historyGroups">
      <Facts name={t('Earlier actions')} items={actions} />
      <Facts name={t('This turn')} items={events} />
      <Facts name={t('Installed this turn')} items={installed} once />
      <Facts name={t('Used this turn')} items={uses} once />
      <Facts name={t('Last turn')} items={last} />
      <label>{t('Mark')}
        <Select value={mark} onChange={e => {
          const next = { ...flags }
          for (const s of centralIds) delete next['mark:' + s]
          if (e.target.value) next['mark:' + e.target.value] = 1
          apply(next)
        }}>
          <option value="">{t('None')}</option>
          {centralIds.map(s => <option key={s} value={s}>{siteTitle(s, t)}</option>)}
        </Select>
      </label>
    </div>
  </details>
}
