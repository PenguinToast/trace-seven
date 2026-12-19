import { catalogKey } from '../i18n/messages.ts'
import { cards } from '../../catalog.ts'
import { gainCredits } from '../../engine/actionTerms.ts'
import { abilityKind } from '../../engine/abilityIdentity.ts'
import { centralIds } from '../../engine/state.ts'
import { installedZone, isId, replaceZone, setupCopy, setupZones, siteNames, siteTitle, slots } from '../../puzzles/editorZones.ts'
import { actionHistory, countActions, groupedFlags, otherActions, turnHistory, withGroupedFlags } from '../../puzzles/turnHistory.ts'
import { openingSerial, openingSide, type Puzzle } from '../../puzzles/types.ts'
import { turnActions, turnStamps } from '../../registry.ts'
import { useLanguage } from '../i18n/language.tsx'
import { SetupHelp } from './SetupHelp.tsx'
import { HistoryFacts, type HistoryItem as Item } from './HistoryFacts.tsx'
import { Select } from '../Select.tsx'
import { useZoneLabel } from './zoneLabels.ts'

export function TurnHistory({ puzzle: p, change }: { puzzle: Puzzle; change: (p: Puzzle) => void }) {
  const { t, card, translate } = useLanguage()
  const zoneLabel = useZoneLabel(p)
  const flags = groupedFlags(p)
  const other = otherActions(flags)
  const apply = (flags: Record<string, number>) => change(withGroupedFlags(p, flags))
  const fact = ({ key, label, detail, server, once }: typeof actionHistory[number]): Item => ({
    key, once, label: key === 'action:credit' ? translate(gainCredits(1).effect) : t(catalogKey(label)),
    detail: [detail && t(catalogKey(detail)), server && siteTitle(server, t)].filter(Boolean).join(' · '),
    count: flags[key],
    set(n) {
      const next = { ...flags }
      if (n) next[key] = n
      else delete next[key]
      if (actionHistory.some(f => f.key === key)) countActions(next, other)
      apply(next)
    },
  })
  const side = openingSide(p)
  const actions = actionHistory.filter(f => !f.side || f.side === side || flags[f.key]).map(fact)
  const abilities = p.abilitiesUsed ?? []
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
    const pile = slots(p, z)
    pile.forEach((value, index) => {
      const slot = typeof value === 'string' ? { id: value } : value
      const key = z + '#' + index
      const copy = setupCopy(z, index)
      const source = {
        copy, id: slot.id, title: card(cards[slot.id]).title,
        location: zoneLabel(z) + (pile.length > 1 ? ' #' + (index + 1) : ''),
      }
      const modes = turnActions[slot.id] ?? []
      for (const action of modes) {
        const { mode } = action
        const used = abilities.find(a => a.copy === copy && a.mode === mode)
        // Keep earlier choices editable after switching the opening side.
        if (action.side !== side && (!used || modes.some(a => a.side === side && a.mode === mode))) continue
        actions.push({
          key: abilityKind(copy, mode), count: used?.count,
          source, label: action.label && translate(action.label), help: action.help?.map(line => translate(line)),
          set(count) {
            const next = abilities.filter(a => a !== used)
            if (count) next.push({ copy, mode, count })
            change(withGroupedFlags({ ...p, abilitiesUsed: next.length ? next : undefined }, flags))
          },
        })
      }
      if (!onBoard && !isId(z) && !z.endsWith('Scored')) return
      function update(copy: typeof slot) {
        const next = pile.slice()
        next[index] = Object.keys(copy).length === 1 ? copy.id : copy
        change(replaceZone(p, z, next))
      }
      if (onBoard) installed.push({ key, source, once: true, count: +(slot.installed === serial), set(n) {
        const copy = { ...slot }
        if (n) copy.installed = serial
        else delete copy.installed
        update(copy)
      } })
      for (const { stamp, label: ability } of turnStamps[slot.id] ?? []) {
        uses.push({ key: key + ':' + stamp, source, once: true, label: t(catalogKey(ability)),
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
  actions.push({ key: 'other', label: t('Other action'), count: other, set(n) {
    const next = { ...flags }
    countActions(next, n)
    apply(next)
  } })
  const mark = centralIds.find(s => flags['mark:' + s]) ?? ''
  const events = current.map(fact), last = previous.map(fact)
  const count = [actions, events, last, installed, uses].flat().filter(i => i.count).length + Number(!!mark)
  return <div className="ps-historyWrap">
    <SetupHelp label={t('Turn history')} help={t('Set what happened before the puzzle starts. This won’t change the board or remaining clicks.')} />
    <details className="ps-history">
      <summary>{t('Turn history')}{count > 0 && <span>{count}</span>}</summary>
      <div className="ps-historyGroups">
        <HistoryFacts side={p.side} name={t('Earlier actions')} items={actions} />
        <HistoryFacts side={p.side} name={t('This turn')} items={events} />
        <HistoryFacts side={p.side} name={t('Installed this turn')} items={installed} />
        <HistoryFacts side={p.side} name={t('Used this turn')} items={uses} />
        <HistoryFacts side={p.side} name={t('Last turn')} items={last} />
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
  </div>
}
