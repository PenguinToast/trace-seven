import { useState, type ReactNode } from 'react'
import type { Action, Face, View } from '../../types.ts'
import type { cardChoices } from '../table/board.ts'
import { choiceLabels, pickCompletion, pickVerb, resolvingCard } from '../table/choiceLabels.ts'
import { extraPiles } from '../table/piles.ts'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText, text, title } from '../shared.tsx'
import { cardStats } from './cardStats.ts'
import { InstallPreference } from '../table/InstallPreference.tsx'
import { installIntent } from '../table/installIntent.ts'
import type { PickDraft } from './pickDraft.ts'
import { IceStats } from '../table/Subroutines.tsx'
import { programRole } from '../table/runWindows.ts'
import { DeckOrder } from './DeckOrder.tsx'
import { PickProgress } from './PickProgress.tsx'

export function CardChooser({
  feedback, choices, view, close, choose, disabled, editInstall, setEditInstall, draft, commit,
}: {
  feedback?: ReactNode
  choices: NonNullable<ReturnType<typeof cardChoices>>
  view: View
  close: () => void
  choose: (a: Action) => void
  draft?: PickDraft
  commit: (keys: string[]) => void
  disabled: boolean
  editInstall: boolean
  setEditInstall: (edit: boolean) => void
}) {
  const [search, filter] = useState('')
  const [detail, inspect] = useState<Face>()
  const needle = search.trim().toLowerCase()
  const { items, alternatives } = choices
  const notes = choiceLabels(view, items.map(({ a }) => a))
  const source = view.focus ?? resolvingCard(view)
  const ordering = draft?.ordering
  const group = draft?.group
  const pile = source?.otherZone && extraPiles[source.otherZone]
  const results = items.filter(({ a, face, zone }) => {
    const card = cards[face.id || '']
    return !needle || [text(a.label), zone, card?.type, ...(card?.subtypes || [])].join(' ').toLowerCase().includes(needle)
  })
  const installing = items.some(({ a }) => a.pickPurpose === 'install')
  const ice = installing && view.run && ['approach-ice', 'encounter-ice'].includes(view.run.phase)
    ? view.servers.flatMap(s => s.ice).find(f => f.uid === view.run?.ice && f.rezzed && f.id) : undefined
  const large = items.length > 6
  return (
    <Modal close={close} wide={large} label={ordering ? 'Arrange R&D' : view.prompt}>
      <div className="pickSheet" data-group={!!group || undefined}>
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
          <h2>{ordering ? 'Arrange the top of R&D' : richText(view.prompt || 'Choose a card')}</h2>
          {ice && <div className="pickIce">
            <button className="bare" data-preview={cards[ice.id!]?.art} onClick={() => inspect(ice)}>
              {title(ice)} <Glyph name="info" />
            </button>
            <IceStats ice={ice} />
          </div>}
          {view.pickHint && <div className="pickHint">{richText(view.pickHint)}</div>}
          {(!draft || draft.fixed > 0) && <PickProgress view={view} />}
          {ordering ? <div className="pickHint">Drag a number or use the arrows.</div> : draft ?
            <div className="pickDraft" role="status">
              <small>{draft.keys.length} / {draft.limit} selected</small>
              {items.length > 6 && draft.keys.length > 0 && <div>
                {draft.selected.map(({ a }) => <button key={a.key} className="bare" data-preview={cards[a.id!]?.art}
                  aria-label={'Deselect ' + a.label} onClick={() => draft.toggle(a)} disabled={disabled}>
                  <Glyph name="minus" />{a.label}
                </button>)}
              </div>}
            </div> : <small aria-live="polite">
            {results.length} {results.length === 1 ? 'card' : 'cards'}
            {items.some(({ a }) => a.installCost != null) && richText(' · ' + view[view.side].credits + '₡ in pool')}
          </small>}
          {feedback}
          <InstallPreference view={view} actions={items.map(({ a }) => a)}
            editInstall={editInstall} setEditInstall={setEditInstall} />
          {items.length > 10 && (
            <input type="search" aria-label="Filter eligible cards" placeholder="Find a name or type"
              value={search} onChange={e => filter(e.target.value)} />
          )}
        </div>
        {ordering ? <DeckOrder rows={draft.selected} offset={draft.fixed} inspect={inspect} edit={draft.edit} disabled={disabled} />
          : <div className={'pickList' + (items.length > 10 ? ' searchable' : '')}>
          {results.map(({ a, face, zone }) => {
            const install = installIntent(view, a, editInstall)
            const picked = draft?.picked(a)
            const duplicate = draft?.duplicate(a)
            const blocked = draft?.blocked(a)
            const verb = pickVerb(view, a)
            const groupMove = picked ? (a.pickGain != null ? verb : group?.commit)
              : duplicate ? 'Copy selected' : draft?.full && group?.remainder ? group.remainder
              : a.pickGain != null ? verb : undefined
            const move = group ? groupMove
              : install?.label ?? (a.installCost != null ? 'Install · ' + a.installCost + '₡' : verb)
            const c = cards[face.id || '']
            const art = face.face ? c?.faces[face.face - 1]?.art : c?.art
            const location = zone === a.label ? '' : zone
            const note = notes.get(a) ??
              [location, ...cardStats(face).map((s) => s.description)].filter(Boolean).join(' · ')
            return (
              <div className="pickTile" key={a.key}>
                <button className="pickCard" data-action={a.key} data-preview={art} disabled={disabled}
                  aria-pressed={group ? picked : undefined} aria-disabled={blocked || undefined}
                  data-action-note={install?.hint} aria-description={install?.hint}
                  aria-haspopup={install?.dialog ? 'dialog' : undefined}
                  onContextMenu={e => { e.preventDefault(); inspect(face) }}
                  onClick={e => {
                    if (e.detail > 1 && !group) return
                    if (e.shiftKey || e.ctrlKey) inspect(face)
                    else if (draft) draft.toggle(a)
                    else choose(a)
                  }}>
                  {art ? <img src={art} alt="" loading="lazy" width="58" height="81" /> : <span aria-hidden="true"><Glyph name="outlineDiamond" /></span>}
                  <span>
                    <strong>{richText(a.label)}</strong>
                    <small>{[note, (installing && c && programRole(c.id)) || c?.type].filter(Boolean).join(' · ')}</small>
                    {move && <b data-trash={move === 'Trash' || move === group?.remainder || undefined}>
                      {picked && <Glyph name="check" />} {richText(move)}
                    </b>}
                    {!install && !!a.replaces?.length && <b>Replaces a card</b>}
                  </span>
                </button>
                {art && <button className="bare pickInfo" aria-label={'Inspect ' + title(face)} onClick={() => inspect(face)}><Glyph name="info" /></button>}
              </div>
            )
          })}
          {!results.length && <button className="bare" onClick={() => filter('')}>No matches · Clear filter</button>}
        </div>}
        <div className="pickFooter">
          <button className="bare" onClick={close}>View board</button>
          {draft && (draft.keys.length > 0 || !alternatives.length) ?
            <button className="primary" disabled={disabled || !draft.canCommit} data-commit-picks
              onClick={() => commit(draft.keys)}>
              {richText(draft.label)}
            </button> : alternatives.map(a => (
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
