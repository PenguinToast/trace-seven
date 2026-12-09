import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState, useLayoutEffect, useRef, type ReactNode } from 'react'
import type { Action, Face, View } from '../../types.ts'
import type { TableBacks } from '../../protocol.ts'
import type { cardChoices } from '../table/board.ts'
import { cardLocations, choiceLabels, zoneLabel, isTrashPick, pickCompletion, pickVerbMessage, resolvingCard } from '../table/choiceLabels.ts'
import { useFaceArt } from '../table/presentation.ts'
import { extraPiles } from '../table/piles.ts'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import { Glyph } from '../icons.tsx'
import { inspectMenu } from './inspectMenu.ts'
import { Details, Modal, richText, text } from '../shared.tsx'
import { cardStats } from './cardStats.ts'
import { ReactionPath } from '../table/Reaction.tsx'
import { IdentitySignature } from '../table/IdentitySignature.tsx'
import { InstallPreference } from '../table/InstallPreference.tsx'
import { installIntent } from '../table/installIntent.ts'
import type { PickDraft } from './pickDraft.ts'
import { IceStats } from '../table/Subroutines.tsx'
import { matchingTypes, programRole } from '../table/runWindows.ts'
import { focusTarget } from '../table/focus.ts'
import { shortcutKey, slots } from '../table/shortcuts.ts'
import { keyLabel, type TableShortcuts } from '../table/useTableShortcuts.ts'
import { DeckOrder } from './DeckOrder.tsx'
import { travelPick } from './pickMotion.ts'
import { PickProgress, PickSteps } from './PickProgress.tsx'
import { Sleeve } from './Sleeve.tsx'

// Both a wrapping row of faces and a grid of search results can end with
// a short row. Follow the nearest column in the rendered layout.
function nextCard(cards: HTMLButtonElement[], from: HTMLElement, key: string) {
  const step = key === 'ArrowRight' || key === 'ArrowDown' ? 1 : -1
  const i = cards.findIndex(card => card.parentElement?.contains(from))
  if (i < 0) return step > 0 ? cards[0] : cards.at(-1)
  if (key === 'ArrowUp' || key === 'ArrowDown') {
    const tile = cards[i].parentElement!
    const center = (el: HTMLElement) => el.offsetLeft + el.offsetWidth / 2
    const column = center(tile)
    const row = cards.map(card => {
      const el = card.parentElement!
      return { card, dy: step * (el.offsetTop - tile.offsetTop), dx: Math.abs(center(el) - column) }
    }).filter(p => p.dy > 0).sort((a, b) => a.dy - b.dy || a.dx - b.dx)
    if (row.length) return row[0].card
  }
  return cards[(i + step + cards.length) % cards.length]
}

export function CardChooser({
  feedback, signature, agenda, choices, view, close, choose, disabled, editInstall, setEditInstall, draft, commit,
  revealed = [], cardBacks, keyboard, cancelable,
}: {
  keyboard?: TableShortcuts
  cancelable?: boolean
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
  const language = useLanguage()
  const { title, t, card: localize, quantity, translate, label: actionLabel } = language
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
  const shortcuts = keyboard?.live && keyboard.enabled && !ordering && !disabled ? keyboard : undefined
  const finish = draft?.canCommit ? shortcuts?.binding('end') : undefined
  useLayoutEffect(() => {
    if (!shortcuts) return
    const { keys, toggle } = shortcuts
    const dialog = sheet.current!.closest('dialog')!
    // Consecutive picks can replace the focused tile without reopening the
    // dialog. Keep the keyboard here without arming a different card.
    if (document.activeElement === document.body && dialog.open) dialog.focus({ preventScroll: true })
    // The dialog's Close button can have initial focus. Keep each chooser
    // local to its dialog, including when a card detail is open above it.
    function navigate(e: KeyboardEvent) {
      const el = e.target
      if (!(el instanceof HTMLElement) || el.closest('dialog') !== dialog || e.defaultPrevented ||
          e.isComposing || e.ctrlKey || e.altKey || e.metaKey || el.isContentEditable) return
      const down = e.key === 'ArrowDown' && !e.shiftKey && el.matches('input[type=search]')
      if (!down && el.closest('input, textarea, select, [role=textbox]')) return
      if (e.repeat && e.key === 'Enter') return e.preventDefault()
      if (!e.shiftKey && e.key.startsWith('Arrow')) {
        const cards = [...dialog.querySelectorAll<HTMLButtonElement>('.pickCard:enabled:not([aria-disabled=true])')]
        const next = nextCard(cards, el, e.key)
        if (next) {
          e.preventDefault()
          focusTarget(next)
        }
        return
      }
      const key = shortcutKey(e)
      if (!key) return
      const slot = slots.findIndex(id => keys[id] === key)
      if (slot < 0 && key !== keys.hints && key !== finish) return
      e.preventDefault()
      if (e.repeat) return
      if (key === finish) return dialog.querySelector<HTMLButtonElement>('[data-commit-picks]:enabled')?.click()
      if (slot < 0) return toggle()
      // Preserve the positions of unavailable cards and completed host picks.
      const card = dialog.querySelectorAll<HTMLButtonElement>('.pickCard')[slot]
      if (card?.matches(':enabled:not([aria-disabled=true])')) {
        focusTarget(card)
        card.click()
      }
    }
    dialog.addEventListener('keydown', navigate)
    return () => dialog.removeEventListener('keydown', navigate)
  }, [shortcuts, finish])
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
  const places = cardLocations(view)
  const notes = choiceLabels(view, items.map(({ a }) => a), language)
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
    return normalize([text(actionLabel(a)), text(a.label), title(face), card?.title, card && !face.face ? localize(card).alias : undefined,
      zone, zoneLabel(places.get(face.uid), language), card?.type, card && t(card.type), ...(card?.subtypes.flatMap(s => [s, t(s)]) || [])].join(' ')).includes(needle)
  })
  const results = held ? rows.filter(item => item !== held.item) : rows
  const count = results.reduce((total, item) => total + item.copies.length, 0)
  const installing = items.some(({ a }) => a.pickPurpose === 'install')
  const ice = installing && view.run && ['approach-ice', 'encounter-ice'].includes(view.run.phase)
    ? view.servers.flatMap(s => s.ice).find(f => f.uid === view.run?.ice && f.rezzed && f.id) : undefined
  const table = !!(steps || group) && items.length <= 6 && items.every(p => p.face.id)
  const sharedZone = table && items.every(p => p.zone === items[0].zone)
  const large = table || items.length > 6 || rows.length > 6
  const prompt = view.promptMessage ? translate(view.promptMessage) : view.prompt || t('Choose a card')
  function optionLabel(a: Action) {
    const completion = pickCompletion(view, a)
    return completion ? translate(completion) : actionLabel(a)
  }
  return (
    <Modal close={close} wide={large} label={ordering ? t('Arrange R&D') : prompt}>
      <div className="pickSheet" ref={sheet} data-group={!!group || !!steps || undefined}>
        <div className="pickSummary">
          {signature && (
            <IdentitySignature key={signature.uid} face={signature} inspect={() => inspect(signature)}>
              {agenda}
            </IdentitySignature>
          )}
          {source?.id && source.uid !== signature?.uid && (
            <button key={source.uid} data-reacting={!!view.reaction?.source || undefined} className="bare pickSource" aria-label={t('Inspect') + ' ' + title(source)} aria-description={pile && t(pile.title)}
              data-preview={cards[source.id]?.art} onClick={() => inspect(source)}>
              {title(source)} <Glyph name="info" />
              {pile && <span className="changeDestination" data-destination={source.otherZone}>
                <Glyph name={pile.icon} /> {t(pile.title)}
              </span>}
            </button>
          )}
          <ReactionPath view={view} named={signature?.id ?? source?.id} />
          {steps && <PickSteps steps={steps} />}
          <h2>{ordering ? t('Arrange the top of R&D') : richText(prompt)}</h2>
          {ice && <div className="pickIce">
            <button className="bare" data-preview={cards[ice.id!]?.art} onClick={() => inspect(ice)}>
              {title(ice)} <Glyph name="info" />
            </button>
            <IceStats ice={ice} />
          </div>}
          {view.pickHint && <div className="pickHint">{richText(view.pickHintMessage ? translate(view.pickHintMessage) : view.pickHint)}</div>}
          {(!ordering || draft.fixed > 0) && <PickProgress view={view} draft={ordering ? undefined : draft} disabled={disabled} />}
          {!draft && !steps && !cancelable && <small aria-live="polite">
            {count !== results.length && (quantity(results.length, 'choice') + ' · ')}
            {quantity(count, 'card')}{flipChoices && ' ' + t('revealed')}
            {items.some(({ a }) => a.installCost != null) && richText(' · ' + t('{0}₡ in pool', { 0: view[view.side].credits }))}
          </small>}
          {feedback}
          <InstallPreference view={view} actions={items.map(({ a }) => a)}
            editInstall={editInstall} setEditInstall={setEditInstall} />
          {searchable && (
            <input type="search" aria-label={t('Search cards')} placeholder={t('Find a name or type')}
              value={search} onChange={e => filter(e.target.value)} />
          )}
        </div>
        {!flipChoices && revealed.length > 0 && <div className="pickRevealed">
          <small>{t('Revealed ·')} {revealed.length}</small>
          <div>{revealed.map((id, i) => {
            const face = { id, uid: 'reveal-' + i }
            const art = faceArt(face)
            return <button key={i} className="bare" aria-label={t('Inspect') + ' ' + title(face)}
              data-preview={art} onClick={() => inspect(face)}>
              {art ? revealedFace(id, art) : title(face)}
            </button>
          })}</div>
        </div>}
        {ordering ? <DeckOrder rows={draft.selected} offset={draft.fixed} inspect={inspect} edit={draft.edit} disabled={disabled} />
          : <div key={step} className={'pickList' + (searchable ? ' searchable' : table ? ' pickFaces' : '')}>
          {rows.map((item, index) => {
            const { a, face, zone, copies } = item
            const chosen = held?.item === item
            const install = installIntent(view, a, editInstall)
            const installHint = install && translate(install.hintMessage)
            const picked = draft?.picked(a)
            const duplicate = !picked && draft?.duplicate(a)
            const blocked = draft?.blocked(a)
            const binding = !chosen && !blocked ? shortcuts?.binding(slots[index]) : undefined
            const verb = pickVerbMessage(view, a)
            const remainder = draft?.full && !picked && !duplicate && group?.remainder
              ? group.remainderMessage ?? msg('@legacy', group.remainder) : undefined
            const groupMove = picked ? (a.pickGain != null ? verb : group && (group.commitMessage ?? msg('@legacy', group.commit)))
              : duplicate ? msg('Copy selected') : remainder ?? (a.pickGain != null ? verb : undefined)
            const move = chosen ? msg('Chosen') : group ? groupMove
              : install?.labelMessage ?? (a.installCost != null ? msg('Install · {0}₡', a.installCost) : verb)
            const destructive = !!remainder || (!chosen && !duplicate && isTrashPick(view, a))
            const checkOnly = table && picked && !group?.remainder && a.pickGain == null
            const c = cards[face.id || '']
            const matches = ice && c && matchingTypes(c.id, ice.iceTypes)
            const art = faceArt(face)
            const location = sharedZone || zone === a.label ? '' : zoneLabel(places.get(face.uid), language)
            const note = notes.get(a) ??
              [location, ...cardStats(face, { language }).map(s => s.description)].filter(Boolean).join(' · ')
            return (
              <div className="pickTile" key={chosen ? 'held/' + a.key : a.key} data-ice-match={matches || undefined}>
                <button className="pickCard" data-action={chosen ? undefined : a.key} data-preview={art} disabled={disabled || chosen}
                  aria-keyshortcuts={binding} data-keycap={binding && shortcuts?.hints ? keyLabel(binding) : undefined}
                  aria-pressed={group ? picked : undefined} aria-disabled={chosen || blocked || undefined}
                  data-action-note={installHint} aria-description={installHint}
                  aria-haspopup={install?.dialog ? 'dialog' : undefined}
                  onContextMenu={e => inspectMenu(e, () => inspect(face))}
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
                  {steps && a.deckPosition && <span className="pickRank">{a.deckPosition === 1 ? t('Top') : '#' + a.deckPosition}</span>}
                  <span>
                    <strong>{richText(actionLabel(a))}{copies.length > 1 && (
                      <span className="pickCopies" role="img" aria-label={copies.length + ' ' + t('copies')}>×{copies.length}</span>
                    )}</strong>
                    {!steps && <small>{[note, c && t((installing && programRole(c.id)) || c.type), matches && t(matches)].filter(Boolean).join(' · ')}</small>}
                    {move && !steps && !checkOnly && <b data-trash={destructive || undefined}>
                      {picked && !table && <Glyph name="check" />} {richText(translate(move))}
                    </b>}
                    {a.installCost != null && a.poolAfter != null && <small>{richText(t('{0}₡ left in pool', { 0: a.poolAfter }))}</small>}
                    {!install && !!a.replaces?.length && <b>{t('Replaces a card')}</b>}
                  </span>
                </button>
                {art && <button className="bare pickInfo" aria-label={t('Inspect') + ' ' + title(face)}
                  onContextMenu={e => inspectMenu(e, () => inspect(face))}
                  onClick={() => inspect(face)}><Glyph name="info" /></button>}
              </div>
            )
          })}
          {!results.length && <button className="bare" onClick={() => filter('')}>{t('No matches · Clear filter')}</button>}
        </div>}
        <div className="pickFooter">
          <button className="bare" onClick={close} disabled={cancelable && disabled}>{t(cancelable ? 'Cancel' : 'View board')}</button>
          {draft && (draft.keys.length > 0 || !alternatives.length) ?
            <button className="primary" disabled={disabled || !draft.canCommit} data-commit-picks
              aria-keyshortcuts={finish} data-keycap={finish && shortcuts?.hints ? keyLabel(finish) : undefined}
              onClick={() => commit(draft.keys)}>
              {richText(translate(draft.labelMessage))}
            </button> : alternatives.map(a => (
            <button data-action={a.key} key={a.key} disabled={disabled} onClick={() => choose(a)}>
              {richText(optionLabel(a))}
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
