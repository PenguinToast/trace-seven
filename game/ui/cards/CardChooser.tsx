import { decisionHint, decisionPrompt } from '../table/prompts.ts'
import { runIce } from '../../decisionLabels.ts'
import { canonicalSpelling, cardLabel } from './names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { ArchivesPicks, useArchivesPicks } from './ArchivesPicks.tsx'
import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCallback, useState, useLayoutEffect, useRef, type ReactNode } from 'react'
import type { Award } from '../table/agendaFeedback.ts'
import type { Action, Face, View } from '../../types.ts'
import type { TableBacks } from '../../protocol.ts'
import type { cardChoices } from '../table/board.ts'
import { cardLocations, choiceLabels, zoneLabel, isTrashPick, pickCompletion, resolvingCard, rigCopies } from '../table/choiceLabels.ts'
import { useFaceArt } from '../table/presentation.ts'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import { Glyph } from '../icons.tsx'
import { NameCards } from './NameCards.tsx'
import { ChoiceSource } from './ChoiceSource.tsx'
import { ArchivesFlipCount, QuickArchives } from './QuickArchives.tsx'
import { ChoiceTile, useFullArt } from './ChoiceTile.tsx'
import { Details, Modal, richText, text } from '../shared.tsx'
import { cardStats } from './cardStats.ts'
import { ReactionPath, repeatedOffer } from '../table/Reaction.tsx'
import { CurrentResources } from '../table/ChangeFeedback.tsx'
import { InstallPreference } from '../table/InstallPreference.tsx'
import { InstallPickActions } from '../table/InstallPick.tsx'
import { ProgramBill } from '../table/ProgramInstall.tsx'
import type { BoardControls } from '../table/useTableControls.ts'
import { pickIntent } from '../table/installIntent.ts'
import type { PickDraft } from './pickDraft.ts'
import { IceStats } from '../table/Subroutines.tsx'
import { matchingTypes, programRole } from '../table/runWindows.ts'
import { focusTarget } from '../table/focus.ts'
import { shortcutKey, slots } from '../table/shortcuts.ts'
import { keyLabel, type TableShortcuts } from '../table/useTableShortcuts.ts'
import { DeckOrder } from './DeckOrder.tsx'
import { travelPick } from './pickMotion.ts'
import { PickProgress, PickReview, PickSteps } from './PickProgress.tsx'
import { PickPublic, PoolTitle } from '../table/PublicPool.tsx'
import { coversAside } from '../table/asideAccess.ts'
import type { PublicPileBatch } from '../table/publicPileBatches.ts'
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
  feedback, signature, choices, view, close, choose, disabled, board, draft, commit,
  revealed = [], award, pools, cardBacks, keyboard, payment,
}: {
  keyboard?: TableShortcuts
  payment?: boolean
  revealed?: string[]
  award?: Award
  pools?: PublicPileBatch[]
  cardBacks?: TableBacks
  feedback?: ReactNode
  signature?: Face
  choices: NonNullable<ReturnType<typeof cardChoices>>
  view: View
  close: () => void
  choose: (a: Action) => void
  draft?: PickDraft
  commit: (keys: string[]) => void
  disabled: NativeDisabled
  board?: BoardControls
}) {
  const language = useLanguage()
  const { title, t, card: localize, quantity, translate, label: actionLabel } = language
  const faceArt = useFaceArt()
  const [search, filter] = useState('')
  const [detail, setDetail] = useState<{ face: Face; key?: string }>()
  const inspect = useCallback((face: Face, action?: Action) => setDetail({ face, key: action?.key }), [])
  const closeDetail = () => setDetail(undefined)
  // Consecutive Archives offers share their dialog, but an inspection
  // must not outlive its card's offer (e.g. another tab acted).
  useLayoutEffect(() => { if (view.archivesQuote) closeDetail() }, [view.archivesQuote])
  const sheet = useRef<HTMLDivElement>(null)
  // Let showModal finish assigning its initial focus. Don't open a soft
  // keyboard automatically on phones or tablets.
  useLayoutEffect(() => {
    if (view.naming && matchMedia('(pointer: fine)').matches)
      sheet.current?.querySelector('input')?.focus({ preventScroll: true })
  }, [view.naming])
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
  const { items, alternatives, hand } = choices
  const skips = alternatives.filter(a => a.mode === 'skip-faceup' && a.accessSource)
  const archives = useArchivesPicks(view, skips)
  const scope = archives.scope
  const [manual, setManual] = useState(false)
  const pickManually = useCallback(() => setManual(true), [])
  const hasQuick = board && !board.taught && !!view.archivesQuote && items.some(item => item.a.archives)
  const quick = hasQuick && !manual
  const inspectedPick = detail?.key && items.find(({ a, face }) => a.key === detail.key && face.uid === detail.face.uid)
  const ordering = draft?.ordering
  const shortcuts = keyboard?.live && keyboard.enabled && !ordering && !disabled && !quick ? keyboard : undefined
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
      if (dialog.querySelector('.pickReview:popover-open')) return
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
  const batch = !ordering && pools?.length === 1 ? pools[0] : undefined
  const wholePool = batch && ((batch.ids.length === items.length && items.every(({ face }, i) => face.id === batch.ids[i])) ||
    (batch.side === 'corp' && batch.destination === 'aside' && coversAside(batch.ids, items))) ? batch : undefined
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
  const source = view.focus ?? resolvingCard(view)
  const group = draft?.group
  // Keep the chosen title in place so the next one doesn't slide under a
  // second tap. Restore it before filtering so its slot stays put in a search.
  const held = hostPick && hostPick.remaining.length === items.length &&
    hostPick.remaining.every((id, i) => items[i].a.id === id) ? hostPick : undefined
  const options = scope ? items.filter(({ a }) => archives.copies.has(a.key)) : held ? items.slice() : items
  if (held) options.splice(held.slot, 0, held.item)
  // A known hand can still use tiles with a filter. Keep deck searches
  // (which have no visible location) and large piles in title rows.
  const table = !ordering && (hand || (!searchable && (!!steps || flipChoices || items.every(item => item.zone)))) &&
    items.every(item => item.face.id)
  const grid = useFullArt(table ? options.length : 0, batch?.side === 'corp' && batch.destination === 'aside')
  const promptMessage = choices.prompt ?? decisionPrompt(view)
  const pickHint = decisionHint(view)
  const prompt = scope ? t('Choose where to skip abilities') : draft?.programs ? t('Choose programs to trash') : promptMessage ? translate(promptMessage) : t('Choose a card')
  // Naming and Quick Archives have their own ordering and labels. Only the
  // manual picker needs to locate, filter and disambiguate each copy.
  const large = !!ordering || table || items.length > 6
  function showSheet(content: ReactNode, wide = large) {
    return <Modal close={scope ? archives.cancel : close} wide={wide} label={ordering ? t('Arrange R&D') : prompt}>
      {content}
      {detail && (
        <Modal wide close={closeDetail} label={cardLabel(title(detail.face))}>
          <Details card={cards[detail.face.id || '']} face={detail.face}
            actions={board && inspectedPick && <InstallPickActions board={board} action={inspectedPick.a} close={closeDetail} />} />
        </Modal>
      )}
    </Modal>
  }

  if (view.naming) return showSheet(
    <NameCards sheet={sheet} view={view} items={items} prompt={prompt} source={source ?? signature}
      inspect={inspect} choose={choose} close={close} shortcuts={shortcuts} disabled={disabled} />)
  if (quick) return showSheet(
    <QuickArchives board={board} items={items} award={award} inspect={inspect}
      manual={pickManually} disabled={disabled} />, true)

  const places = cardLocations(view)
  const notes = choiceLabels(view, items.map(({ a }) => a), language)
  const rows = !needle ? options : options.filter(({ a, face, zone }) => {
    const card = cards[face.id || '']
    return normalize([text(actionLabel(a)), text(a.label), title(face), canonicalSpelling(card), card && !face.face ? localize(card).alias : undefined,
      zone, zoneLabel(places.get(face.uid), language), card?.type, card && t(catalogKey(card.type)), ...(card?.subtypes.flatMap(s => [s, t(catalogKey(s))]) || [])].join(' ')).includes(needle)
  })
  const results = held ? rows.filter(item => item !== held.item) : rows
  const count = results.reduce((total, item) => total + item.copies.length, 0)
  const installing = items.some(({ a }) => a.pickPurpose === 'install')
  const encountered = installing && view.run && ['approach-ice', 'encounter-ice'].includes(view.run.phase)
    ? runIce(view) : undefined
  const ice = encountered?.rezzed && encountered.id ? encountered : undefined
  // Keep the ice beside potential breakers. For a resource install during
  // a subroutine, its existing disclosure can also carry the ice details.
  const foldIce = ice && view.cascades?.some(c => c.ice.uid === ice.uid) &&
    items.every(item => cards[item.face.id ?? '']?.type === 'resource')
  const handCopies = hand ? rigCopies(view[view.side].hand) : undefined
  const trash = !ordering && items.every(({ a }) => isTrashPick(view, a) || a.pickPurpose === 'discard')
  const sharedZone = table && items.every(p => p.zone === items[0].zone)
  const pool = items.some(({ a }) => a.installCost != null) && t('{0}₡ in pool', { 0: view[view.side].credits })
  const showCount = !draft && !steps && !payment && (flipChoices || wholePool?.ids.length !== count) &&
    (!table || searchable || count > 3 || count !== results.length || flipChoices)
  const repeated = repeatedOffer(view, alternatives)
  const sourceButton = (face: Face) =>
    <ChoiceSource key={face.uid} face={face} reacting={!!view.reaction?.source}
      suffix={face.uid === source?.uid ? repeated?.suffix : undefined} inspect={() => inspect(face)} />
  function optionLabel(a: Action) {
    const completion = repeated?.label(a) ?? pickCompletion(view, a)
    return completion ? translate(completion) : actionLabel(a)
  }
  return showSheet(
      <div className="pickSheet" ref={sheet} data-trash={trash || undefined} data-group={!!group || !!steps || undefined}>
        <div className="pickSummary">
          {(signature || source?.id || pool) && <div className="pickSources">
            {signature && sourceButton(signature)}
            {source?.id && source.uid !== signature?.uid && sourceButton(source)}
            {pool && <span className="pickPool">{richText(pool)}</span>}
          </div>}
          <ReactionPath view={view} named={signature?.id ?? source?.id} counted={!!repeated} />
          {steps && <PickSteps steps={steps} />}
          <h2>{ordering ? t('Arrange the top of R&D') : richText(prompt)}
            {items[0]?.a.pickPurpose === 'access' && <ArchivesFlipCount view={view} />}
          </h2>
          {hasQuick && !scope && <button data-archives-quick onClick={() => setManual(false)}>{t('Quick picks')}</button>}
          {wholePool && !(flipChoices && wholePool.destination === 'reveal') &&
            <PoolTitle batch={wholePool} named={[signature?.id, source?.id]} />}
          {ice && !foldIce && <div className="pickIce">
            {ice.uid !== source?.uid && <button className="bare" data-preview={faceArt(ice)} onClick={() => inspect(ice)}>
              {cardLabel(title(ice))} <Glyph name="info" />
            </button>}
            <IceStats ice={ice} />
          </div>}
          {pickHint && <div className="pickHint">{richText(translate(pickHint))}</div>}
          {(!draft || (ordering && draft.fixed > 0)) && <PickProgress view={view} disabled={disabled} />}
          {showCount && <small aria-live="polite">
            {count !== results.length && (quantity(results.length, 'choice') + ' · ')}
            {quantity(count, 'card')}{flipChoices && ' ' + t('revealed')}
          </small>}
          {feedback}
          {!payment && <CurrentResources view={view} ice={foldIce ? ice : undefined} inspect={inspect} />}
          {board && <InstallPreference board={board} actions={items.map(({ a }) => a)} />}
          {searchable && (
            <input type="search" aria-label={t('Search cards')} placeholder={t('Find a name or type')}
              value={search} onChange={e => filter(e.target.value)} />
          )}
        </div>
        {!!pools?.length && !wholePool && <PickPublic batches={pools} inspect={inspect} named={[signature?.id, source?.id]} />}
        {!pools?.length && !flipChoices && revealed.length > 0 && <div className="pickRevealed">
          <small>{t('Revealed ·')} {revealed.length}</small>
          <div>{revealed.map((id, i) => {
            const face = { id, uid: 'reveal-' + i }
            const art = faceArt(face)
            return <button key={i} className="bare" aria-label={t('Inspect') + ' ' + title(face)}
              data-preview={art} onClick={() => inspect(face)}>
              {art ? revealedFace(id, art) : cardLabel(title(face))}
            </button>
          })}</div>
        </div>}
        {ordering ? <DeckOrder rows={draft.selected} offset={draft.fixed} inspect={inspect} edit={draft.edit} disabled={disabled} />
          : <div key={step} ref={grid} data-pool-cut={wholePool?.destination === 'discard' ? wholePool.ids.length : undefined}
              className={'pickList' + (searchable ? ' searchable' : '') + (table ? ' pickFaces' : '')}>
          {rows.map((item, index) => {
            const { a, face, zone, copies } = item
            const chosen = held?.item === item
            const { install, verb, move: singleMove, dialog } = pickIntent(view, a, board?.editInstall)
            const installHint = install && translate(install.hintMessage)
            const picked = scope ? scope.copies.has(a.key) : draft?.picked(a)
            const program = draft?.programs && view.programInstall?.programs.find(p => p.uid === face.uid)
            const duplicate = !picked && draft?.duplicate(a)
            const blocked = draft?.blocked(a)
            const binding = !chosen && !blocked ? shortcuts?.binding(slots[index]) : undefined
            const remainder = draft?.full && !picked && !duplicate && group?.remainder
              ? group.remainderMessage ?? msg('@legacy', group.remainder) : undefined
            const groupMove = picked ? (a.pickGain != null ? verb : group && (group.commitMessage ?? msg('@legacy', group.commit)))
              : duplicate ? msg('Copy selected') : remainder ?? (a.pickGain != null ? verb : undefined)
            const move = scope ? msg(picked ? 'Skip' : 'Ask me') : chosen ? msg('Chosen') : group ? groupMove : singleMove
            const destructive = !!remainder || (!chosen && !duplicate && isTrashPick(view, a))
            const checkOnly = !scope && table && ((payment && group) || (picked && !group?.remainder && a.pickGain == null))
            const number = payment && picked ? draft!.keys.indexOf(a.key) + 1 : undefined
            const rank = steps && a.deckPosition && (a.deckPosition === 1 ? t('Top') : '#' + a.deckPosition)
            const c = cards[face.id || '']
            const matches = ice && c && matchingTypes(c.id, ice.iceTypes)
            const art = faceArt(face)
            const spot = places.get(face.uid)
            const copy = handCopies?.get(face.uid) ?? spot?.copy
            const location = sharedZone || zone === a.label ? '' : spot?.copy ? t('Rig') : zoneLabel(spot, language)
            const note = (hand || spot?.copy ? undefined : notes.get(a)) ??
              [location, ...cardStats(face, { language }).map(s => s.description)].filter(Boolean).join(' · ')
            const detail = [note, (!table || installing) && c && t(catalogKey((installing && programRole(c.id)) || c.type)),
              matches && t(catalogKey(matches))].filter(Boolean).join(' · ')
            return (
              <ChoiceTile key={chosen ? 'held/' + a.key : a.key} face={face} art={art} row={!table}
                matches={!!matches} destructive={destructive || trash} marked={rank || number || (table && picked)}
                reveal={art && flipChoices ? revealedFace(face.id!, art) : undefined}
                action={a} copies={copies.length} copy={copy} inspect={() => inspect(face, chosen || draft || scope ? undefined : a)}
                button={{
                  'data-action': chosen ? undefined : a.key, disabled: disabled || visibleLimit(chosen, 'selection'),
                  'data-review-pick': (!chosen && !draft && board?.canReviewPrograms(a)) || undefined,
                  'data-hand-card': hand && destructive ? face.uid : undefined,
                  'aria-keyshortcuts': binding, 'data-keycap': binding && shortcuts?.hints ? keyLabel(binding) : undefined,
                  'aria-pressed': group || scope ? picked : undefined, 'aria-disabled': visibleLimit(chosen || blocked, 'selection') || undefined,
                  'data-action-note': installHint,
                  'aria-description': number ? t('Payment order') + ' · ' + number
                    : payment && verb ? translate(verb) : installHint,
                  'aria-haspopup': dialog && !draft ? 'dialog' : undefined,
                  onClick: e => {
                    if (e.detail > 1 && !group) return
                    if (scope) archives.toggle('copies', copies)
                    else if (draft) draft.toggle(a)
                    else {
                      if (!held && a.pickPurpose === 'host' && a.pickByTitle)
                        setHostPick({ slot: items.indexOf(item), item, remaining: items.filter(i => i !== item).map(i => i.a.id) })
                      const from = e.currentTarget.querySelector('.choiceArt, img')
                      if (step != null && from && face.id)
                        lastStep.current = { step, id: face.id, from: from.getBoundingClientRect() }
                      choose(a)
                    }
                  },
                }}>
                {!steps && detail && <small>{detail}</small>}
                {program && <b data-trash={draft?.programs?.removed.has(face.uid) || undefined}>
                  {t(draft?.programs?.removed.has(face.uid) ? 'Trash' : 'Keep')} · {richText(program.memory + '[mu]')}
                </b>}
                {!program && move && !steps && !checkOnly && <b className={table && !draft && !chosen ? 'choiceVerb' : undefined} data-trash={destructive || undefined}>
                  {picked && !table && <Glyph name="check" />} {richText(translate(move))}
                  {dialog && !draft && <>&nbsp;<Glyph name="launch" /></>}
                </b>}
                {a.installCost != null && a.poolAfter != null && <small>{richText(t('{0}₡ left in pool', { 0: a.poolAfter }))}</small>}
                {!install && !!a.replaces?.length && <b>{t('Replaces a card')}</b>}
              </ChoiceTile>
            )
          })}
          {!results.length && <button className="bare" onClick={() => filter('')}>{t('No matches · Clear filter')}</button>}
        </div>}
        <div className="pickFooter">
          {draft?.programs && <ProgramBill view={view} draft={draft} />}
          <button className="bare" onClick={scope ? archives.cancel : close} disabled={payment && disabled}>{t(scope ? 'Back' : payment ? 'Cancel' : choices.offer && !choices.automatic ? 'Back' : 'View board')}</button>
          {draft && !ordering && !draft.programs && <PickReview view={view} draft={draft} disabled={disabled} payment={payment} copies={handCopies} />}
          {draft && (draft.programs || draft.keys.length > 0 || !alternatives.length) ?
            <button className="primary" disabled={disabled || visibleLimit(!draft.canCommit, 'selection')} data-commit-picks
              aria-keyshortcuts={finish} data-keycap={finish && shortcuts?.hints ? keyLabel(finish) : undefined}
              onClick={() => commit(draft.keys)}>
              {richText(translate(draft.labelMessage))}
            </button> : <>
            {alternatives.filter(a => !scope && !skips.includes(a)).map(a => (
              <button data-action={a.key} data-skip={a.mode === 'skip-faceup' || undefined} key={a.key} disabled={disabled} onClick={() => choose(a)}>
                {richText(optionLabel(a))}
              </button>
            ))}
            {!!skips.length && <ArchivesPicks plan={archives} skips={skips} disabled={disabled}
              choose={choose} commit={commit} />}
          </>}
        </div>
      </div>, large || rows.length > 6)
}
