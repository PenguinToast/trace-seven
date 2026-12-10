import { msg } from '../../engine/messages.ts'
import { isDeclineRestMode } from '../../engine/gameplayMessages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import type { Action, Face } from '../../types.ts'
import type { BoardControls } from './useTableControls.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { identityName } from '../cards/names.ts'
import { TurnOrder } from './TurnOrder.tsx'
import { orderDescription, triggerPlaces } from './Reaction.tsx'
import { rigCopies, sourceDetails } from './choiceLabels.ts'
import { useFaceArt } from './presentation.ts'

export type TriggerEntry = { a: Action; face: Face; name: string; detail: string; place: string }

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
  const faceArt = useFaceArt()
  const { v, pressed, select, control, preview } = board
  const [show, setShow] = useState(false)
  const sites = triggerPlaces(v)
  const copies = v.actions.some(a => isDeclineRestMode(a.mode)) ? rigCopies(v.rig) : undefined
  const entries = actions.map(a => {
    const f = face(a)
    const name = display(f)
    const site = sites.get(f.uid)
    const full = label(a)
    const count = counts?.get(a)
    const copy = copies?.get(f.uid)
    const place = count ? '' : copy ? ['#' + copy, sourceDetails(v, f, language)].filter(Boolean).join(' · ')
      : site ? translate(site) : full === name ? '' :
      full.startsWith(name + ' · ') ? full.slice(name.length + 3) : full
    const amount = a.triggerIncome
    const held = amount && f.counters?.credit
    const detail = amount
      ? '+' + amount + '₡' + (held ? ' · ' + t('{0}₡ left', { 0: held - amount }) : '')
      : orderDescription(a, f, language)
    return { a, face: f, name: identityName(name) + (count ? ' ×' + count : ''), detail, place }
  })
  function renderGroup(group: TriggerEntry[]) {
    const { name, a } = group[0]
    const detail = a.triggerIncome ? '' : group[0].detail
    const many = group.length > 1
    return <div className="triggerGroup" key={JSON.stringify([a.id, name, detail])}>
      {many && <div className="triggerCaption">
        <b>{name}</b>{detail && <span>{richText(detail)}</span>}
      </div>}
      <div className={many ? 'triggerCopies' : ''}>
        {group.map(({ a, face, place, detail: effect }) => {
          const source = [name, place].filter(Boolean).join(' · ')
          return <div key={a.card} className="candidate" {...preview.link(undefined, a.card)}>
            <button {...control(a)} data-kind={a.kind} data-preview={faceArt(face)}
              aria-label={text(t('Resolve') + ' ' + source)} aria-description={text(effect)}
              onClick={() => pressed(a.key)}>
              <span className="reactionOption">
                <strong>{many ? place || name : name}{!many && place && <em> · {place}</em>}</strong>
                {effect && (!many || a.triggerIncome) && <span>{richText(effect)}</span>}
              </span>
            </button>
            <button aria-label={t('Inspect') + ' ' + source} title={t('Inspect') + ' ' + source} onClick={() => select(face)}>
              <Glyph name="info" />
            </button>
          </div>
        })}
      </div>
    </div>
  }
  const payouts = entries.filter(e => e.a.triggerIncome)
  const combine = payouts.length >= 2
  const income = groups(payouts)
  const total = payouts.reduce((sum, e) => sum + e.a.triggerIncome!, 0)
  return <div className="triggerQueue">
    {v.reaction?.order && <TurnOrder key={board.decisionId} entries={entries} order={v.reaction.order} board={board} />}
    {combine && <section aria-label={t('Credit payouts')} className="triggerPayouts">
      <div>
        <button data-collect onClick={() => pressed(payouts[0].a.key, false, { pickKeys: payouts.map(e => e.a.key) })}>
          {richText(translate(msg('Collect {0}₡', total)))} · {payouts.length} {t('payouts')}
        </button>
        <button data-hint={!show && payouts.some(e => control(e.a)['data-hint']) || undefined} aria-expanded={show} onClick={() => setShow(!show)}>
          {show ? t('Hide') : t('Pick one')} <Glyph name="chevron" />
        </button>
      </div>
      {show ? income.map(renderGroup) :
        <span>{income.map(g => g[0].name + (g.length > 1 ? ' ×' + g.length : '')).join(' · ')}</span>}
    </section>}
    {groups(combine ? entries.filter(e => !e.a.triggerIncome) : entries).map(renderGroup)}
  </div>
}
