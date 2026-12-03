import { useState, useLayoutEffect, useRef, type ReactNode } from 'react'
import type { Action, Face, View } from '../../types.ts'
import type { TableBacks } from '../../protocol.ts'
import type { cardChoices } from '../table/board.ts'
import { choiceLabels, isTrashPick, pickCompletion, pickVerb, resolvingCard } from '../table/choiceLabels.ts'
import { useFaceArt } from '../table/presentation.ts'
import { extraPiles } from '../table/piles.ts'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import { Glyph } from '../icons.tsx'
import { Details, Modal, richText, text, title } from '../shared.tsx'
import { cardStats } from './cardStats.ts'
import { ReactionPath } from '../table/Reaction.tsx'
import { IdentitySignature } from '../table/IdentitySignature.tsx'
import { InstallPreference } from '../table/InstallPreference.tsx'
import { installIntent } from '../table/installIntent.ts'
import type { PickDraft } from './pickDraft.ts'
import { IceStats } from '../table/Subroutines.tsx'
import { matchingTypes, programRole } from '../table/runWindows.ts'
import { DeckOrder } from './DeckOrder.tsx'
import { travelPick } from './pickMotion.ts'
import { PickProgress, PickSteps } from './PickProgress.tsx'
import { Sleeve } from './Sleeve.tsx'

export function CardChooser({
  feedback, signature, agenda, choices, view, close, choose, disabled, editInstall, setEditInstall, draft, commit,
  revealed = [], cardBacks,
}: {
  revealed?: string[]
  cardBacks?: TableBacks
  feedback?: ReactNode
  signature?: Face
  agenda?: ReactNode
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
  const faceArt = useFaceArt()
  const [search, filter] = useState('')
  const [detail, inspect] = useState<Face>()
  const sheet = useRef<HTMLDivElement>(null)
  const lastStep = useRef<{ step: number; id: string; from: DOMRect } | undefined>(undefined)
  const steps = view.pickSteps
  const step = steps?.findIndex(s => !s.id)
  useLayoutEffect(() => {
    const prev = lastStep.current
    lastStep.current = undefined
    if (prev && steps?.[prev.step]?.id === prev.id)
      return travelPick(prev.from, sheet.current!.querySelector('[data-step="' + prev.step + '"]'))
  }, [step])
  const needle = normalize(search)
  const { items, alternatives } = choices
  const ordering = draft?.ordering
  // Flip the choices themselves when they are the whole reveal. For a
  // subset (e.g. only one installable card), keep the full group separate.
  const flipChoices = !ordering && revealed.length === items.length &&
    items.every(({ face }, i) => face.id === revealed[i])
  function revealedFace(id: string, src: string) {
    const side = cards[id].side
    return <span className="pickReveal">
      <Sleeve side={side} back={cardBacks?.[side]} />
      <img src={src} alt="" width="58" height="81" />
    </span>
  }
  const searchable = items.length > 10 || !!search
  const [hostPick, setHostPick] = useState<{
    slot: number
    item: typeof items[number]
    remaining: (string | undefined)[]
  }>()
  const notes = choiceLabels(view, items.map(({ a }) => a))
  const source = view.focus ?? resolvingCard(view)
  const group = draft?.group
  const pile = source?.otherZone && extraPiles[source.otherZone]
  // Keep the chosen title in place so the next one doesn't slide under a
  // second tap. Restore it before filtering so its slot stays put in a search.
  const held = hostPick && hostPick.remaining.length === items.length &&
    hostPick.remaining.every((id, i) => items[i].a.id === id) ? hostPick : undefined
  const options = held ? items.slice() : items
  if (held) options.splice(held.slot, 0, held.item)
  const rows = !needle ? options : options.filter(({ a, face, zone }) => {
    const card = cards[face.id || '']
    return normalize([text(a.label), zone, card?.type, ...(card?.subtypes || [])].join(' ')).includes(needle)
  })
  const results = held ? rows.filter(item => item !== held.item) : rows
  const count = results.reduce((total, item) => total + item.copies.length, 0)
  const installing = items.some(({ a }) => a.pickPurpose === 'install')
  const ice = installing && view.run && ['approach-ice', 'encounter-ice'].includes(view.run.phase)
    ? view.servers.flatMap(s => s.ice).find(f => f.uid === view.run?.ice && f.rezzed && f.id) : undefined
  const table = !!(steps || group) && items.length <= 6 && items.every(p => p.face.id)
  const sharedZone = table && items.every(p => p.zone === items[0].zone)
  const large = table || items.length > 6 || rows.length > 6
  return (
    <Modal close={close} wide={large} label={ordering ? 'Arrange R&D' : view.prompt}>
      <div className="pickSheet" ref={sheet} data-group={!!group || !!steps || undefined}>
        <div className="pickSummary">
          {signature && (
            <IdentitySignature key={signature.uid} face={signature} inspect={() => inspect(signature)}>
              {agenda}
            </IdentitySignature>
          )}
          {source?.id && source.uid !== signature?.uid && (
            <button key={source.uid} data-reacting={!!view.reaction?.source || undefined} className="bare pickSource" aria-label={'Inspect ' + title(source)} aria-description={pile?.title}
              data-preview={cards[source.id]?.art} onClick={() => inspect(source)}>
              {title(source)} <Glyph name="info" />
              {pile && <span className="changeDestination" data-destination={source.otherZone}>
                <Glyph name={pile.icon} /> {pile.title}
              </span>}
            </button>
          )}
          <ReactionPath view={view} named={signature?.id ?? source?.id} />
          {steps && <PickSteps steps={steps} />}
          <h2>{ordering ? 'Arrange the top of R&D' : richText(view.prompt || 'Choose a card')}</h2>
          {ice && <div className="pickIce">
            <button className="bare" data-preview={cards[ice.id!]?.art} onClick={() => inspect(ice)}>
              {title(ice)} <Glyph name="info" />
            </button>
            <IceStats ice={ice} />
          </div>}
          {view.pickHint && <div className="pickHint">{richText(view.pickHint)}</div>}
          {(!ordering || draft.fixed > 0) && <PickProgress view={view} draft={ordering ? undefined : draft} disabled={disabled} />}
          {!draft && !steps && <small aria-live="polite">
            {count !== results.length && (results.length + (results.length === 1 ? ' choice · ' : ' choices · '))}
            {count} {count === 1 ? 'card' : 'cards'}{flipChoices && ' revealed'}
            {items.some(({ a }) => a.installCost != null) && richText(' · ' + view[view.side].credits + '₡ in pool')}
          </small>}
          {feedback}
          <InstallPreference view={view} actions={items.map(({ a }) => a)}
            editInstall={editInstall} setEditInstall={setEditInstall} />
          {searchable && (
            <input type="search" aria-label="Filter eligible cards" placeholder="Find a name or type"
              value={search} onChange={e => filter(e.target.value)} />
          )}
        </div>
        {!flipChoices && revealed.length > 0 && <div className="pickRevealed">
          <small>Revealed · {revealed.length}</small>
          <div>{revealed.map((id, i) => {
            const face = { id, uid: 'reveal-' + i }
            const art = faceArt(face)
            return <button key={i} className="bare" aria-label={'Inspect ' + title(face)}
              data-preview={art} onClick={() => inspect(face)}>
              {art ? revealedFace(id, art) : title(face)}
            </button>
          })}</div>
        </div>}
        {ordering ? <DeckOrder rows={draft.selected} offset={draft.fixed} inspect={inspect} edit={draft.edit} disabled={disabled} />
          : <div key={step} className={'pickList' + (searchable ? ' searchable' : table ? ' pickFaces' : '')}>
          {rows.map(item => {
            const { a, face, zone, copies } = item
            const chosen = held?.item === item
            const install = installIntent(view, a, editInstall)
            const picked = draft?.picked(a)
            const duplicate = !picked && draft?.duplicate(a)
            const blocked = draft?.blocked(a)
            const verb = pickVerb(view, a)
            const remainder = draft?.full && !picked && !duplicate ? group?.remainder : undefined
            const groupMove = picked ? (a.pickGain != null ? verb : group?.commit)
              : duplicate ? 'Copy selected' : remainder ?? (a.pickGain != null ? verb : undefined)
            const move = chosen ? 'Chosen' : group ? groupMove
              : install?.label ?? (a.installCost != null ? 'Install · ' + a.installCost + '₡' : verb)
            const destructive = !!remainder || (!chosen && !duplicate && isTrashPick(view, a))
            const checkOnly = table && picked && !group?.remainder && a.pickGain == null
            const c = cards[face.id || '']
            const matches = ice && c && matchingTypes(c.id, ice.iceTypes)
            const art = faceArt(face)
            const location = sharedZone || zone === a.label ? '' : zone
            const note = notes.get(a) ??
              [location, ...cardStats(face).map((s) => s.description)].filter(Boolean).join(' · ')
            return (
              <div className="pickTile" key={chosen ? 'held/' + a.key : a.key} data-ice-match={matches || undefined}>
                <button className="pickCard" data-action={chosen ? undefined : a.key} data-preview={art} disabled={disabled || chosen}
                  aria-pressed={group ? picked : undefined} aria-disabled={chosen || blocked || undefined}
                  data-action-note={install?.hint} aria-description={install?.hint}
                  aria-haspopup={install?.dialog ? 'dialog' : undefined}
                  onContextMenu={e => { e.preventDefault(); inspect(face) }}
                  onClick={e => {
                    if (e.detail > 1 && !group) return
                    if (e.shiftKey || e.ctrlKey) inspect(face)
                    else if (draft) draft.toggle(a)
                    else {
                      if (!held && a.pickPurpose === 'host' && a.pickByTitle)
                        setHostPick({ slot: items.indexOf(item), item, remaining: items.filter(i => i !== item).map(i => i.a.id) })
                      const img = e.currentTarget.querySelector('img')
                      if (step != null && img && face.id)
                        lastStep.current = { step, id: face.id, from: img.getBoundingClientRect() }
                      choose(a)
                    }
                  }}>
                  {!art ? <span aria-hidden="true"><Glyph name="outlineDiamond" /></span>
                    : flipChoices && face.id ? revealedFace(face.id, art)
                    : <img src={art} alt="" loading="lazy" width="58" height="81" />}
                  {table && picked && <span className="pickRank pickCheck"><Glyph name="check" /></span>}
                  {steps && a.deckPosition && <span className="pickRank">{a.deckPosition === 1 ? 'Top' : '#' + a.deckPosition}</span>}
                  <span>
                    <strong>{richText(a.label)}{copies.length > 1 && (
                      <span className="pickCopies" role="img" aria-label={copies.length + ' copies'}>×{copies.length}</span>
                    )}</strong>
                    {!steps && <small>{[note, (installing && c && programRole(c.id)) || c?.type, matches].filter(Boolean).join(' · ')}</small>}
                    {move && !steps && !checkOnly && <b data-trash={destructive || undefined}>
                      {picked && !table && <Glyph name="check" />} {richText(move)}
                    </b>}
                    {a.installCost != null && a.poolAfter != null && <small>{richText(a.poolAfter + '₡ left in pool')}</small>}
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
