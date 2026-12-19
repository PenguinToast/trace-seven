import { msg } from '../../engine/messages.ts'
import { isDeclineRestMode } from '../../engine/gameplayMessages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import type { Action, Face } from '../../types.ts'
import type { BoardControls } from './useTableControls.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { compactName } from '../cards/names.ts'
import { TriggerAbility, TriggerOrder } from './TriggerOrder.tsx'
import { orderDescription, triggerPlaces } from './Reaction.tsx'
import { rigCopies, sourceDetails } from './choiceLabels.ts'

export type TriggerEntry = { a: Action; face: Face; name: string; copy?: number; detail: string; place: string }

// A remembered list identifies cards. A batch may offer the same card
// once per target, in menu order. Draft and submit the distinct wire keys.
function orderedKeys(entries: TriggerEntry[], cards: string[]) {
  if (entries.length !== cards.length) return
  const keys = new Map<string, string[]>()
  for (const { a, face } of entries) {
    const group = keys.get(face.uid)
    if (group) group.push(a.key)
    else keys.set(face.uid, [a.key])
  }
  const result: string[] = []
  for (const uid of cards) {
    const key = keys.get(uid)?.shift()
    if (!key) return
    result.push(key)
  }
  return result
}

// Eligibility, amounts and consequences come from the current menu.
// Share a description only when the effects actually read alike.
function groups(items: TriggerEntry[]) {
  const groups = new Map<string, TriggerEntry[]>()
  for (const e of items) {
    const key = JSON.stringify([e.a.id, e.name, e.a.triggerIncome ? '' : e.detail])
    const group = groups.get(key)
    if (group) group.push(e)
    else groups.set(key, [e])
  }
  return [...groups.values()].sort(([a], [b]) => a.name.localeCompare(b.name))
}

export function TriggerQueue({ board, actions, counts, face, label }: {
  board: BoardControls
  actions: Action[]
  counts?: Map<Action, number>
  face: (a: Action) => Face
  label: (a: Action) => string
}) {
  const language = useLanguage()
  const { title: display, translate, t, text } = language
  const { v, pressed, control } = board
  const [show, setShow] = useState(false)
  const sites = triggerPlaces(v)
  const copies = rigCopies(v.rig)
  const detailed = v.actions.some(a => isDeclineRestMode(a.mode))
  const entries = actions.map(a => {
    const f = face(a)
    const name = display(f)
    const site = sites.get(f.uid)
    const full = label(a)
    const count = counts?.get(a)
    const copy = count ? undefined : copies.get(f.uid)
    const where = copy && detailed ? sourceDetails(v, f, language) :
      count || copy ? '' : site ? translate(site) : full === name ? '' :
      full.startsWith(name + ' · ') ? full.slice(name.length + 3) : full
    // When the site or copy replaces the menu suffix, retain the target
    // the engine appended to distinguish two triggers on the same card.
    const last = a.labelMessage?.key === '@join' && a.labelMessage.args?.[1]
    const target = (site || copy) && typeof last === 'object' && last.key === '@card' ? translate(last) : ''
    const place = [where, target].filter(Boolean).join(' · ')
    const amount = a.triggerIncome
    const held = amount && f.counters?.credit
    const detail = amount
      ? '+' + amount + '₡' + (held ? ' · ' + t('{0}₡ left', { 0: held - amount }) : '')
      : orderDescription(a, f, language)
    return { a, face: f, name: compactName(f, name) + (count ? ' ×' + count : ''), copy, detail, place }
  })
  function renderGroup(group: TriggerEntry[]) {
    const { name, a } = group[0]
    const detail = a.triggerIncome ? '' : group[0].detail
    const many = group.length > 1
    return <div className="triggerGroup" key={JSON.stringify([a.id, name, detail])}>
      {many && detail && <div className="triggerCaption">{richText(detail)}</div>}
      <div className={many ? 'triggerCopies' : ''}>
        {group.map(entry => <TriggerAbility key={entry.a.key} board={board} entry={entry}
          shared={many && !!detail} />)}
      </div>
    </div>
  }
  const payouts = entries.filter(e => e.a.triggerIncome)
  const combine = payouts.length >= 2
  const income = groups(payouts)
  const total = payouts.reduce((sum, e) => sum + e.a.triggerIncome!, 0)
  const order = v.reaction?.order
  const sequence = order && orderedKeys(entries, order.cards)
  const collect = translate(payouts.length < entries.length ? msg('Collect {0}₡ first', total) : msg('Collect {0}₡', total))
  // Numbers on the art identify copies, regardless of the drafted order.
  // Corp copies use their root locations instead. Identify partial groups
  // even if only one copy of that title will pay out.
  const sources = income.map(group => {
    const { name, a } = group[0]
    const partial = entries.some(e => e.a.id === a.id && !e.a.triggerIncome)
    const labels = group.map(e => e.copy ? '#' + e.copy : partial ? e.place : '')
    return name + (labels.every(Boolean) ? ' ' + labels.join(' + ') : group.length > 1 ? ' ×' + group.length : '')
  }).join(' · ')
  const bulk = combine && <section aria-label={t('Credit payouts')} className="triggerPayouts">
    <div>
      <button data-collect aria-label={text(collect + ' · ' + sources)}
        onClick={() => pressed(payouts[0].a.key, false, { pickKeys: payouts.map(e => e.a.key) })}>
        <span>{richText(collect)}{income.length > 1 && ' · ' + payouts.length + ' ' + t('payouts')}</span>
        <small>{sources}</small>
      </button>
      {!sequence && <button data-hint={!show && payouts.some(e => control(e.a)['data-hint']) || undefined} aria-expanded={show} onClick={() => setShow(!show)}>
        {show ? t('Hide') : t('Pick one')} <Glyph name="chevron" />
      </button>}
    </div>
    {show && !sequence && income.map(renderGroup)}
  </section>
  return <div className="triggerQueue">
    {order && sequence
      ? <TriggerOrder key={JSON.stringify([board.decisionId, sequence])} entries={entries} initial={sequence} order={order} board={board}>{bulk}</TriggerOrder>
      : <>{bulk}{groups(combine ? entries.filter(e => !e.a.triggerIncome) : entries).map(renderGroup)}</>}
  </div>
}
