import { useState } from 'react'
import type { Action, Face } from '../../types.ts'
import type { BoardControls } from './useTableControls.ts'
import { Glyph } from '../icons.tsx'
import { richText, text, title } from '../shared.tsx'
import { identityName } from '../cards/names.ts'
import { orderDescription } from './Reaction.tsx'
import { faceArt } from './presentation.ts'

type Entry = { a: Action; face: Face; name: string; detail: string; place: string }

// Eligibility, amounts and consequences come from the current menu.
// Share a description only when the effects actually read alike.
function groups(items: Entry[]) {
  const groups = new Map<string, Entry[]>()
  for (const e of items) {
    const key = JSON.stringify([e.a.id, e.name, e.detail])
    const group = groups.get(key)
    if (group) group.push(e)
    else groups.set(key, [e])
  }
  return [...groups.values()].sort(([a], [b]) => a.name.localeCompare(b.name))
}

export function TriggerQueue({ board, actions, face, label }: {
  board: BoardControls
  actions: Action[]
  face: (a: Action) => Face
  label: (a: Action) => string
}) {
  const { v, pressed, select, control, preview } = board
  const [show, setShow] = useState(false)
  const sites = new Map<string, string>()
  for (const s of v.servers) for (const f of s.root) {
    if (s.root.filter(t => t.id === f.id).length === 1) sites.set(f.uid, s.label)
  }
  const entries = actions.map(a => {
    const f = face(a)
    const name = title(f)
    const full = label(a)
    // For a lone copy in the root, the server name is enough.
    // Else keep the ordinary menu's copy and location labels.
    const place = sites.get(f.uid) ?? (full === name ? '' :
      full.startsWith(name + ' · ') ? full.slice(name.length + 3) : full)
    const detail = a.triggerIncome ? '' : orderDescription(a, f)
    return { a, face: f, name: identityName(name), detail, place }
  })
  function renderGroup(group: Entry[]) {
    const { name, detail, a } = group[0]
    const many = group.length > 1
    return <div className="triggerGroup" key={JSON.stringify([a.id, name, detail])}>
      {many && <div className="triggerCaption">
        <b>{name}</b>{detail && <span>{richText(detail)}</span>}
      </div>}
      <div className={many ? 'triggerCopies' : ''}>
        {group.map(({ a, face, place }) => {
          const amount = a.triggerIncome
          const held = amount && face.counters?.credit
          const effect = amount ? '+' + amount + '₡' + (held ? ' · ' + (held - amount) + '₡ left' : '') : detail
          const source = [name, place].filter(Boolean).join(' · ')
          return <div key={a.card} className="candidate" {...preview.link(undefined, a.card)}>
            <button {...control(a)} data-kind={a.kind} data-preview={faceArt(face)}
              aria-label={text('Resolve ' + source)} aria-description={text(effect)}
              onClick={() => pressed(a.key)}>
              <span className="reactionOption">
                <strong>{many ? place || name : name}{!many && place && <em> · {place}</em>}</strong>
                {effect && (!many || amount) && <span>{richText(effect)}</span>}
              </span>
            </button>
            <button aria-label={'Inspect ' + source} title={'Inspect ' + source} onClick={() => select(face)}>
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
    {combine && <section aria-label="Credit payouts" className="triggerPayouts">
      <div>
        <button data-collect onClick={() => pressed(payouts[0].a.key, false, { pickKeys: payouts.map(e => e.a.key) })}>
          {richText('Collect ' + total + '₡')} · {payouts.length} payouts
        </button>
        <button data-hint={!show && payouts.some(e => control(e.a)['data-hint']) || undefined} aria-expanded={show} onClick={() => setShow(!show)}>
          {show ? 'Hide' : 'Pick one'} <Glyph name="chevron" />
        </button>
      </div>
      {show ? income.map(renderGroup) :
        <span>{income.map(g => g[0].name + (g.length > 1 ? ' ×' + g.length : '')).join(' · ')}</span>}
    </section>}
    {groups(combine ? entries.filter(e => !e.a.triggerIncome) : entries).map(renderGroup)}
  </div>
}
