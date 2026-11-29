import { useState, type ReactNode } from 'react'
import type { Action, Face, View } from '../../types.ts'
import type { cardChoices } from '../table/board.ts'
import { choiceLabels, pickCompletion, pickVerb } from '../table/choiceLabels.ts'
import { extraPiles } from '../table/piles.ts'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText, text, title } from '../shared.tsx'
import { cardStats } from './cardStats.ts'
import { InstallPreference } from '../table/InstallPreference.tsx'
import { installIntent } from '../table/installIntent.ts'
import { PickProgress } from './PickProgress.tsx'

export function CardChooser({
  feedback, choices, view, close, choose, disabled, editInstall, setEditInstall,
}: {
  feedback?: ReactNode
  choices: NonNullable<ReturnType<typeof cardChoices>>
  view: View
  close: () => void
  choose: (a: Action) => void
  disabled: boolean
  editInstall: boolean
  setEditInstall: (edit: boolean) => void
}) {
  const [search, filter] = useState('')
  const [detail, inspect] = useState<Face>()
  const needle = search.trim().toLowerCase()
  const { items, alternatives } = choices
  const notes = choiceLabels(view, items.map(({ a }) => a))
  const source = view.focus
  const pile = source?.otherZone && extraPiles[source.otherZone]
  const results = items.filter(({ a, face, zone }) => {
    const card = cards[face.id || '']
    return !needle || [text(a.label), zone, card?.type, ...(card?.subtypes || [])].join(' ').toLowerCase().includes(needle)
  })
  const large = items.length > 6
  return (
    <Modal close={close} wide={large}>
      <div className="pickSheet">
        <div className="pickSummary">
          {source?.id && (
            <button className="bare pickSource" aria-label={'Inspect ' + title(source)} aria-description={pile?.title}
              data-preview={cards[source.id]?.art} onClick={() => inspect(source)}>
              {title(source)} <Glyph name="info" />
              {pile && <span className="changeDestination" data-destination={source.otherZone}>
                <Glyph name={pile.icon} /> {pile.title}
              </span>}
            </button>
          )}
          <h2>{richText(view.prompt || 'Choose a card')}</h2>
          <PickProgress view={view} />
          <small aria-live="polite">
            {results.length} {results.length === 1 ? 'card' : 'cards'}
            {items.some(({ a }) => a.installCost != null) && richText(' · ' + view[view.side].credits + '₡ in pool')}
          </small>
          {feedback}
          <InstallPreference view={view} actions={items.map(({ a }) => a)}
            editInstall={editInstall} setEditInstall={setEditInstall} />
          {items.length > 10 && (
            <input type="search" aria-label="Filter eligible cards" placeholder="Find a name or type"
              value={search} onChange={e => filter(e.target.value)} />
          )}
        </div>
        <div className={'pickList' + (items.length > 10 ? ' searchable' : '')}>
          {results.map(({ a, face, zone }) => {
            const install = installIntent(view, a, editInstall)
            const move = install?.label ?? (a.installCost != null ? 'Install · ' + a.installCost + '₡' : pickVerb(view, a))
            const c = cards[face.id || '']
            const art = face.face ? c?.faces[face.face - 1]?.art : c?.art
            const location = zone === a.label ? '' : zone
            const note = notes.get(a) ??
              [location, ...cardStats(face).map((s) => s.description)].filter(Boolean).join(' · ')
            return (
              <div className="pickTile" key={a.key}>
                <button className="pickCard" data-action={a.key} data-preview={art} disabled={disabled}
                  data-action-note={install?.hint} aria-description={install?.hint}
                  aria-haspopup={install?.dialog ? 'dialog' : undefined}
                  onContextMenu={e => { e.preventDefault(); inspect(face) }}
                  onClick={e => {
                    if (e.detail > 1) return
                    if (e.shiftKey || e.ctrlKey) inspect(face)
                    else choose(a)
                  }}>
                  {art ? <img src={art} alt="" loading="lazy" width="58" height="81" /> : <span aria-hidden="true"><Glyph name="outlineDiamond" /></span>}
                  <span>
                    <strong>{richText(a.label)}</strong>
                    <small>{[note, c?.type].filter(Boolean).join(' · ')}</small>
                    {move && <b data-trash={move === 'Trash' || undefined}>{richText(move)}</b>}
                    {!install && !!a.replaces?.length && <b>Replaces a card</b>}
                  </span>
                </button>
                {art && <button className="bare pickInfo" aria-label={'Inspect ' + title(face)} onClick={() => inspect(face)}><Glyph name="info" /></button>}
              </div>
            )
          })}
          {!results.length && <button className="bare" onClick={() => filter('')}>No matches · Clear filter</button>}
        </div>
        <div className="pickFooter">
          <button className="bare" onClick={close}>View board</button>
          {alternatives.map(a => (
            <button data-action={a.key} key={a.key} disabled={disabled} onClick={() => choose(a)}>
              {richText(pickCompletion(view, a) ?? a.label)}
            </button>
          ))}
        </div>
      </div>
      {detail && (
        <Modal wide close={() => inspect(undefined)}>
          <Details card={cards[detail.id || '']} face={detail} />
        </Modal>
      )}
    </Modal>
  )
}
