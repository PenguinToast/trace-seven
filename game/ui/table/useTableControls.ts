import { rigCard } from '../../engine/visitRig.ts'
import { runIce } from '../../decisionLabels.ts'
import { decisionId as identifyDecision } from '../../liveMove.ts'
import { orderedScores } from './scoreOrder.ts'
import { decisionPrompt } from './prompts.ts'
import { eventRewind } from '../../engine/eventWindow.ts'
import { pending as pendingRequest } from '../disabled.ts'
import { useShallowStable, useTableEvents } from './useTableEvents.ts'
import { adjustSplit, paymentRanges, type Split } from './fundingSplit.ts'
import { useState, useEffect, useContext, useRef, useMemo, useLayoutEffect, useCallback, type ReactNode } from 'react'
import { msg, type Message } from '../../engine/messages.ts'
import type { StructuredLog } from '../../engine/logMessages.ts'
import { canBreak } from '../../engine/breakPlan.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cardLocations } from './choiceLabels.ts'
import { choiceLinks } from './choiceLinks.ts'
import { activeCurrent, activeLockdown } from './lockdown.ts'
import { pickDraft } from '../cards/pickDraft.ts'
import { identityChoice } from './choiceLabels.ts'
import { board, canKeepAll, cardChoices, cardOffers, discardPrompt, isCardPick, nextActionView, runConfirmation } from './board.ts'
import { useActionPreview } from './actionPreview.ts'
import { useBreakSelection } from './Subroutines.tsx'
import { exceptionQuotes } from './subroutineChoices.ts'
import type { Action, Face, MovePlan, Side } from '../../types.ts'
import { sides, type Snapshot, retiredChapter } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import type { Boundary } from './matchBoundary.ts'
import type { recommend } from '../../ai.ts'
import { titleMessage } from '../cards/names.ts'
import { coachTip, lessonHint } from '../../story/coach.ts'
import { TablePreferences } from './TablePreferences.tsx'
import { AccountStorage, local, stored, tab, useStored } from '../storage.ts'
import type { RigOrder } from './rigOrder.ts'
import type { Review } from './Review.tsx'
import { centrals, describeBoard, discardName, guidePoint, pileOf, type GuidePoint } from './presentation.ts'
import { discardButton, focusTarget, followLesson, followPlay, handChoiceTarget, reframeBoard, reveal, runTarget, serverChoice } from './focus.ts'
import { encounterBranch } from './runRoute.ts'
import type { ArchivesOrder } from '../cards/useArchivesOrder.ts'
import { useTableMotion } from './motion.tsx'
import type { GameTipId } from '../../gameTips.ts'
import { useBoardGestureTips } from './useBoardGestureTips.ts'
import { optionalProgramReview } from './installIntent.ts'
import { canBuffer, canInspectAfter, nextInspection, nextRepeat, repeatLimit } from './repeatAction.ts'

type Pending = { request: { decision: string }; play?: { from: Snapshot; action: Action; repeat: boolean }; accepted?: boolean }

// The match owns the outstanding receipt and buffered presses. Only the
// elements and their event handlers should be replaced on a DOM repair.
export function useTableRequests() {
  const [pending, setPending] = useState<Pending>()
  const queued = useRef(0)
  return { pending, setPending, queued }
}

// Only the starting-position editor supplies write bindings. Preview and
// recording use the usual seat projection and inspection/choice controls.
type PositionEditor = {
  card: (face: Face) => void
  zone: (zone: import('../../puzzles/types.ts').PuzzleZone, server?: string) => void
  setup: () => void
  newServer?: () => void
}

export type LogTimeMode = 'off' | 'full' | 'both'

export type TableProps = {
  claimTip?: (id: GameTipId) => Promise<boolean>
  learnTip?: (id: GameTipId) => void
  seenTips?: readonly GameTipId[]
  openTips?: (id: GameTipId) => void
  editor?: { log: StructuredLog[]; position?: PositionEditor; panel?: ReactNode; finished?: ReactNode; actionsOnly?: boolean; recordedPayment?: number[] }
  boundary?: Boundary
  viewingControls?: (chatDock: HTMLDivElement | null) => ReactNode
  navigation?: { warning?: string; report?: () => void; afterAbandon?: () => void; render: (close: () => void, log: () => void) => ReactNode }
  puzzle?: import('../puzzles.tsx').PuzzleControls
  snap: Snapshot
  chapter?: Chapter
  opponentOnline?: boolean
  opponentPace?: import('../opponentPace.ts').OpponentPace
  waiting?: boolean
  command?: (key: string, plan?: MovePlan) => Promise<unknown>
  retry?: () => void
  review?: Review
  result: ReactNode
}

// Keep one selection, command guard and lesson filter across the board,
// action list and discard dialogs. All three act on the same snapshot.
export function useTableControls(
  { editor, puzzle, snap, waiting, command, review, result, learnTip, seenTips, opponentPace }: TableProps,
  { pending, setPending, queued }: ReturnType<typeof useTableRequests>,
) {
  const { view, brief: b } = snap
  const side = view.side
  const position = JSON.stringify([b.id, b.branch, b.revision, side])
  const learning = b.runId === 'lessons'
  const [tutorial, setTutorial] = useStored(learning ? 'coaching' : 'campaign-tips', learning)
  const instruction = command && snap.instruction
  const scripted = command && b.lesson && !snap.independent
  const live = !!command && !review && !snap.spectator && !instruction && !scripted && !view.winner
  const quoted = useMemo(() => live && !snap.rewind ? nextActionView(view) : undefined, [live, snap.rewind, view])
  const [planningAt, planAt] = useState<string>()
  const planning = !!quoted && planningAt === position
  if (planningAt && !planning) planAt(undefined)
  const v = planning ? quoted : view
  // The first play from either seat claims the combined menu. Route
  // an off-turn ability through the same card controls as an ordinary play.
  const responses = command && !review && !snap.spectator && !instruction && !v.winner && v.decision !== side
    ? v.responses : undefined
  const allActions = useMemo(
    () => (!command ? [] : instruction
      ? v.actions.filter(a => a.key === instruction.key || instruction.alternatives?.includes(a.key))
      : responses ?? v.actions),
    [v, !!command, instruction, responses],
  )
  const mode = planning ? 'prepared' : responses ? 'response' : instruction
    ? instruction.practice ? 'practice' : 'lesson' : live ? 'ordinary' : 'review'
  const decisionId = useMemo(() => identifyDecision(b, v, allActions, mode),
    [position, v, allActions, mode])
  const coaching = !retiredChapter(b) && (v.mission || learning)
  const language = useLanguage()
  const showTip = tutorial && !!command && !instruction && !!coaching
  const tip = useMemo(() => showTip ? coachTip({ ...v, decklist: snap.decklist }) : undefined,
    [showTip, v, snap.decklist])
  const [selected, setSelected] = useState<Face>(),
    [zone, inspect] = useState<{ title: string | Message; faces: Face[]; side?: Side; discard?: Side; score?: Side; detail?: Face; standalone?: boolean; links?: string }>()
  const [more, setMore] = useState(false),
    [popup, open] = useState('')
  const [advice, setAdvice] = useState<ReturnType<typeof recommend>>()
  const [hintStatus, setHintStatus] = useState<'loading' | 'failed'>()
  const [drag, setDrag] = useState('')
  const { quick, groupRig, stackCopies } = useContext(TablePreferences)!
  useLayoutEffect(() => {
    setAdvice(undefined)
    setHintStatus(undefined)
  }, [decisionId, quick])
  // Only persist a player's choice. An unset mode follows the full log's
  // width each time it opens. Preserve the original toggle's true/false.
  const [timeMode, showTimes] = useState<LogTimeMode | undefined>(() => {
    const saved = stored<unknown>('logTimes', undefined)
    if (typeof saved === 'boolean') return saved ? 'both' : 'off'
    if (saved === 'full') return saved
  })
  function setTimeMode(mode: LogTimeMode) {
    local.set('logTimes', JSON.stringify(mode === 'full' ? 'full' : mode === 'both'))
    showTimes(mode)
  }
  const [detailedLog, setDetailedLog] = useStored('detailedLog', false)
  const scope = useContext(AccountStorage) ?? 'guest'
  const rigKey = scope + '.rigOrder.' + b.id
  const [arranged, arrange] = useState<{ key: string; order: RigOrder }>()
  const rigOrder = useMemo(() => arranged?.key === rigKey ? arranged.order : stored<RigOrder>(rigKey, {}, tab), [arranged, rigKey])
  function orderRig(rows: string[][]) {
    const order = { ...rigOrder, [groupRig ? 'groupedRows' : 'mixedRows']: rows }
    tab.set(rigKey, JSON.stringify(order))
    arrange({ key: rigKey, order })
  }
  const [replacement, setReplace] = useState<{ key: string; plan?: MovePlan }>()
  const [warned, setWarned] = useState<{ decision: string; key: string; plan: MovePlan }>()
  const keyboardMove = useRef(false)
  const focusAfter = useRef<{ revision: number; basic?: HTMLButtonElement } | undefined>(undefined)
  const coachingDeck = learning && tutorial && side === 'runner' ? snap.decklist : undefined
  const discard = useMemo(() => {
    if (instruction && !instruction.keep) return
    const prompt = discardPrompt(v, allActions)
    return prompt && { ...prompt, coachingDeck, required: instruction?.keep }
  }, [allActions, instruction, v, coachingDeck])
  const actions = useMemo(() => discard ? allActions.filter(a => !a.discardCount) : allActions, [allActions, discard])
  // A projection can be decoded again while a dialog is open. Keep only
  // the key in its draft and render and submit the current signed offer.
  const replacing = replacement && actions.find(a => a.key === replacement.key)
  const replace = replacing && { action: replacing, plan: replacement?.plan }
  // Reading a card with no answer on it mustn't filter the pending menu.
  // Inspecting an eligible copy still shows its own actions.
  const reading = selected && live && v.decision === side && v.phase === 'choice' && !discard &&
    !actions.some(a => a.card === selected.uid) ? selected : undefined
  const chosen = reading ? undefined : selected
  const offers = useMemo(() => cardOffers(actions), [actions])
  const installed = useMemo(() => new Set(v.servers.flatMap(s => [...s.ice, ...s.root])), [v.servers])
  const menu = useMemo(() => board(v, actions, chosen, !!instruction, offers), [v, actions, chosen, !!instruction, offers])
  const lockdown = useMemo(() => activeLockdown(v), [v])
  const current = useMemo(() => activeCurrent(v), [v.corp.other, v.runner.other])
  const links = useMemo(() => choiceLinks(v, language, lockdown?.face, current), [v, language, lockdown, current])
  const preview = useActionPreview(menu, drag)
  const picks = useMemo(() => instruction ? undefined : cardChoices(v, actions), [v, actions, instruction])
  const buffer = live && !waiting && !editor && !planning && !snap.rewind
  const play = buffer && pending?.play
  const sameDecision = pending?.request.decision === decisionId
  // Keep the matching offer after the receipt too. A double click can
  // arrive on either side of a board update and must obey the same guard.
  const repeatOffer = useMemo(() => {
    if (!play || !play.repeat) return
    if (sameDecision) return v === play.from.view ? play.action : undefined
    return nextRepeat(play.from, play.action, snap)
  }, [play, sameDecision, v, snap])
  const followed = useMemo(() => play && !sameDecision
    ? nextInspection(play.from, play.action, snap) : undefined, [play, sameDecision, snap])
  const followedCard = play && sameDecision && v === play.from.view && canInspectAfter(v, play.action)
    ? play.action.card : followed?.uid
  const busy = sameDecision || (!!repeatOffer && (!pending?.accepted || queued.current > 0))
  // A disconnect can invalidate a queued repeat before the move receipt
  // arrives. Keep its request until we get a new decision or a rejection.
  useLayoutEffect(() => {
    if (!pending || repeatOffer || followedCard || (sameDecision && !pending.play)) return
    // A receipt may already have updated the request since this render.
    setPending(current => current !== pending ? current : sameDecision ? { request: pending.request } : undefined)
  }, [pending, repeatOffer, followedCard, sameDecision, setPending])
  // An install picker can request review for just this decision.
  const [editDecision, setEditDecision] = useState<string>()
  const editInstall = editDecision === decisionId
  const setEditInstall = (edit: boolean) => setEditDecision(edit ? decisionId : undefined)
  const [draft, setDraft] = useState<{ decision: string; keys: string[] }>()
  const draftKeys = draft?.decision === decisionId ? draft.keys : undefined
  const editDraft = (keys: string[]) => setDraft({ decision: decisionId, keys })
  const selection = useMemo(() => pickDraft(v, picks, draftKeys, editDraft), [v, picks, draftKeys, decisionId])
  const [picker, setPicker] = useState<{ decision: string; shown: boolean }>()
  const showPicks = (shown: boolean) => setPicker({ decision: decisionId, shown })
  const picking = picks && !chosen && !zone && !popup && !snap.rewind &&
    (picker?.decision === decisionId ? picker.shown : picks.automatic)
  const memoryControls = live && side === 'runner' && !editor?.position
  const canReviewPrograms = useCallback((a: Action) => memoryControls && !editInstall && optionalProgramReview(v, a),
    [memoryControls, editInstall, v])
  // Free play inside a lesson is still part of the tutorial, even with coaching off.
  const tipsEnabled = live && !editor && !learning && !b.lesson && !snap.rewind && !result
  const [usedTips, setUsedTips] = useState<GameTipId[]>([])
  const recordUse = useCallback((id: GameTipId) => {
    setUsedTips(used => used.includes(id) ? used : [...used, id])
    learnTip?.(id)
  }, [learnTip])
  const learn = tipsEnabled && learnTip ? recordUse : undefined
  const inspected = useRef<{ last?: string, distinct: boolean }>({ distinct: false })
  const mouseInspected = (uid: string) => {
    if (!learn) return
    const history = inspected.current
    history.distinct ||= !!history.last && history.last !== uid
    history.last = uid
  }
  const taught = instruction && allActions.find(a => a.key === instruction.key)
  // Keep the installed card's ordinary boost. Only the encounter picker
  // treats a boost paid from the grip as an offer to break subroutines.
  const canPickGrip = live && !planning && side === 'runner' && (v.decision === side || !!responses)
  const breakActions = useMemo(() => canPickGrip
    ? exceptionQuotes(v, actions.map(a => a.gripBreak ? { ...a, breakQuote: a.gripBreak } : a))
    : actions, [actions, canPickGrip, v])
  const breaks = useBreakSelection(decisionId, instruction && !instruction.practice ? undefined : breakActions, chosen)
  const [gripDraft, setGrip] = useState<{ key: string; subs: number[] }>()
  const gripSource = gripDraft && canPickGrip && !snap.rewind && actions.find(a => a.key === gripDraft.key)
  const breaker = gripSource && gripSource.gripPump && rigCard(v, gripSource.card)
  const grip = gripSource && breaker &&
    (!gripDraft.subs.length || gripSource.gripBreak && canBreak(gripSource.gripBreak, gripDraft.subs))
    ? { source: gripSource, breaker, subs: gripDraft.subs } : undefined
  const startGrip = (source: Action, subs: number[]) => {
    if (canPickGrip && !busy && !waiting && !snap.rewind)
      setGrip({ key: source.key, subs })
  }
  const fullGrip = useCallback((a: Action) => {
    if (!canPickGrip || !a.gripBreak) return false
    const ice = runIce(v)
    const remaining = ice?.subs?.flatMap((s, i) => s.fired || s.broken ? [] : [i])
    return !!remaining && canBreak(a.gripBreak, remaining)
  }, [canPickGrip, v])
  const [hintAt, setHintAt] = useState<string>()
  const practiceHint = hintAt === decisionId
  const [returnZone, setReturnZone] = useState<typeof zone>()
  const returnToHand = useRef<Face>(undefined)
  const cancel = () => {
    setReturnZone(undefined)
    breaks.clear()
    setSelected(undefined)
    if (popup === 'readCard' || popup === 'offerCard') open('')
    setMore(false)
    setAdvice(undefined)
    setHintStatus(undefined)
  }
  const back = () => {
    if (chosen && !returnZone && (menu.targets.size || menu.rootHosts.size) && v[side].hand.includes(chosen)) {
      returnToHand.current = chosen
    } else if (keyboardMove.current && selected) {
      const s = sides.find((s) => v[s].discard.includes(selected))
      const origin = s
        ? discardButton(s)
        : document.querySelector<HTMLElement>('.table [data-uid="' + CSS.escape(selected.uid) + '"]')
      origin?.focus()
    }
    cancel()
    if (returnZone) inspect(returnZone)
  }
  const chooseInstall = (action: Action) => {
    if (!command || busy || waiting || snap.rewind || !action.serverInstall || !actions.includes(action)) return
    setReplace({ key: action.key })
  }
  const pressed = (key: string, confirmed = false, plan: MovePlan = {}, drop?: DOMRect) => {
    if (!command || waiting || (snap.rewind && key !== 'concede')) return
    if (busy) {
      if (repeatOffer?.key === key && !Object.keys(plan).length &&
          queued.current < repeatLimit(v, repeatOffer) - Number(sameDecision)) queued.current++
      return
    }
    const a = allActions.find((a) => a.key === key)
    if (!a && (confirmed || plan.gripBreak)) return
    if (canPickGrip && a?.gripPump && !plan.gripBreak) return startGrip(a, [])
    if (a && selection && isCardPick(a) && !plan.pickKeys && !plan.trashInstalled) {
      selection.toggle(a)
      inspect(undefined)
      cancel()
      if (picks?.offBoard) showPicks(true)
      return
    }
    if (a?.serverInstall && !Object.keys(plan).length) {
      if (!canKeepAll(a) || (editInstall && isCardPick(a))) return chooseInstall(a)
      // Includes selecting a card when an effect supplies the destination.
      plan = { trashInstalled: [] }
    }
    if (editInstall && memoryControls && a && isCardPick(a) && optionalProgramReview(v, a) && !Object.keys(plan).length)
      plan = { reviewPrograms: true }
    if (!confirmed && a?.replaces?.length) {
      setReplace({ key, plan })
      return
    }
    setReplace(undefined)
    const reason = a && runConfirmation(a, allActions.length)
    if (reason) {
      setWarned({ decision: decisionId, key, plan })
      return
    }
    send(key, a, plan, drop)
  }
  const send = (key: string, a: Action | undefined, plan: MovePlan, drop?: DOMRect, remaining?: number) => {
    if (!command) return
    if (a && keyboardMove.current) {
      const origin = document.activeElement
      const basic = origin instanceof HTMLButtonElement && origin.matches('.basicCell') && origin.dataset.action === key
        ? origin : undefined
      focusAfter.current = { revision: b.revision, basic }
    }
    if (a) gestures.moved(a, plan.runServer, !!drop)
    if (plan.reviewPrograms || (key === 'review-programs' && !v.reviewPrograms)) learn?.('program-install')
    // A queued press already has origins from the new board's layout effect.
    if (!planning && remaining === undefined) motion.rememberPlay(a, plan, drop)
    const request = { decision: decisionId }
    const next: Pending = { request }
    if (buffer && a && !Object.keys(plan).length) {
      const repeat = canBuffer(v, a)
      if (repeat || canInspectAfter(v, a)) next.play = { from: snap, action: a, repeat }
    }
    queued.current = remaining ?? 0
    setPending(next)
    // Hold the selected destination layout until its replacement arrives.
    // Clearing it here collapses New remote and the hand between frames.
    if (!a) cancel()
    inspect(undefined)
    if (popup !== 'timing' || editor && puzzle?.position.side !== v.side) open('')
    // The receipt may arrive before React displays the next decision.
    // Retire the old keys now. Only a one-step receipt can authorize a repeat.
    const finish = (revision?: unknown) => setPending(current => {
      if (current?.request !== request) return current
      if (typeof revision !== 'number' || revision <= b.revision) return
      return current.play && revision === b.revision + 1
        ? { ...current, accepted: true } : { request }
    })
    command(key, plan).then(finish, error => { finish(); throw error })
  }
  // The board and our command receipt arrive separately. Never send ahead
  // of either, or replay clicks after another tab wins a race for the move.
  useEffect(() => {
    if (pending?.accepted && !sameDecision && repeatOffer && queued.current)
      send(repeatOffer.key, repeatOffer, {}, undefined, queued.current - 1)
  }, [pending, repeatOffer, sameDecision])
  const warning = warned?.decision === decisionId && allActions.find(a => a.key === warned.key)
  const reason = warning && runConfirmation(warning, allActions.length)
  const runPrompt = warning && reason && !busy && !waiting && !snap.rewind && !v.winner ? {
    action: warning, reason,
    close: () => setWarned(undefined),
    confirm: () => {
      setWarned(undefined)
      send(warning.key, warning, warned.plan)
    },
  } : undefined
  if (warned && !runPrompt) setWarned(undefined)
  const reviewPrograms = (a: Action) => {
    if (actions.includes(a) && canReviewPrograms(a)) pressed(a.key, false, { reviewPrograms: true })
  }
  const commitPicks = (keys: string[]) => {
    if (!selection?.programs) return pressed(keys[0], false, { pickKeys: keys })
    const key = keys[0] ?? picks?.alternatives.find(a => a.mode === 'decline')?.key
    if (key && selection.canCommit)
      pressed(key, true, { trashInstalled: selection.selected.map(item => item.face.uid) })
  }
  const breakSelected = (source: Action) => {
    const offer = breaks.sources.find(a => a === source)
    if (offer?.gripBreak) return startGrip(offer, breaks.picked)
    if (offer?.exceptSub !== undefined) return pressed(offer.key)
    if (offer) pressed(offer.key, false, { breakPlan: { ice: offer.breakQuote.ice, subs: breaks.picked } })
  }
  const playAt = (a: Action, site?: string, drop?: DOMRect) => {
    if (site && a.runTargets && !a.runTargets.includes(site)) return
    pressed(a.key, false, site && a.runTargets ? { runServer: site } : {}, drop)
  }
  const select = (f: Face) => {
    if (editor?.position) return editor.position.card(f)
    if (editor?.panel) {
      if (f.id) inspect({ title: titleMessage(f), faces: [f], detail: f })
      return
    }
    inspect(undefined)
    cancel()
    if (zone) setReturnZone(zone)
    if (breaks.supportsSelection(f.uid)) breaks.pick(breaks.picked)
    setSelected(f)
  }
  const onMove = !snap.spectator && v.decision === side
  const payment = v.funding
  const recorded = editor?.recordedPayment
  const paymentId = useMemo(() => payment && JSON.stringify([decisionId, payment.sources, recorded]), [payment, decisionId, recorded])
  const [funds, setFunds] = useState<{ id: string; split?: Split; focus?: string }>()
  // Editing starts from the saved amounts. Suggested can still clear that
  // selection and return to the engine's normal payment order.
  const paymentDraft = useMemo(() => {
    if (!paymentId) return
    if (funds?.id === paymentId) return funds
    if (!recorded || !payment) return
    let i = 0
    const amounts = payment.sources.map(s => s.assigned ?? recorded[i++])
    return { id: paymentId, split: { amounts, edited: [] }, focus: undefined }
  }, [paymentId, funds])
  function editPayment(split?: Split, focus?: string) {
    setFunds(paymentId ? { id: paymentId, split, focus } : undefined)
  }
  const events = useTableEvents({
    cancel, select, pressed, playAt, chooseInstall, editPayment, setEditInstall, breakSelected, startGrip,
    commitPicks, reviewPrograms, mouseInspected, orderRig,
  })
  const payable = live && onMove && !!payment && !busy && !waiting && !snap.rewind
  const payCards = useMemo(() => {
    const payCards = new Map<string, { amount: number; full: boolean; add(): void }>()
    if (!payable || !payment) return payCards
    const split = paymentDraft?.split ?? { amounts: payment.sources.map(s => s.assigned ?? s.suggested ?? 0), edited: [] }
    const ranges = paymentRanges(payment, split)
    payment.sources.forEach((s, i) => {
      if (!s.uid || s.suggested == null) return
      const amount = split.amounts[i]
      payCards.set(s.uid, { amount, full: amount === ranges[i].max, add() {
        events.cancel()
        inspect(undefined)
        editPayment(adjustSplit(payment, split, i, amount + 1), s.uid)
      } })
    })
    return payCards
  }, [payable, payment, paymentDraft, paymentId, events])
  const handChoice = live && onMove && !chosen && !!picks?.hand
  const covered = !!result && !review
  useLayoutEffect(() => {
    if (!covered) return
    open('')
    cancel()
    inspect(undefined)
    const overlay = document.querySelector<HTMLElement>('.table .overlay')
    if (overlay && !overlay.contains(document.activeElement)) overlay.focus({ preventScroll: true })
  }, [covered])

  // Reset before React commits the new decision. Measuring it once with
  // the previous selection still active produces the wrong landing slots.
  const motion = useTableMotion(snap, review, stackCopies, groupRig, rigOrder)
  const { timeline } = motion
  const [selectionFrame, setSelectionFrame] = useState({ v, decisionId, timeline })
  const selectionView = selectionFrame.v
  const changedTimeline = selectionFrame.timeline !== timeline
  if (selectionView !== v || selectionFrame.decisionId !== decisionId || changedTimeline) {
    setSelectionFrame({ v, decisionId, timeline })
    // A refreshed projection can reorder the same signed choices. Preserve
    // the player's draft only within the same live seat and planning mode.
    const retained = live && !snap.rewind && !changedTimeline && decisionId === selectionFrame.decisionId
    if (!retained) {
      setGrip(undefined)
      setReplace(undefined)
      cancel()
      if (followed && followed.uid === selected?.uid) setSelected(followed)
    }
    if (retained && selected) {
      const fresh = cardLocations(v).get(selected.uid)?.face
      setSelected(fresh?.id === selected.id ? fresh : undefined)
    }
    // A selected card's inspector belongs to this view. Don't reopen it
    // on the next prompt's focus after a move or a replay seek.
    if (selected && popup === 'detail') open('')
    // Puzzle results stay on the board so the solver can step back. A bot
    // or another tab can end play while a live match dialog is open.
    if (v.winner && popup === 'timing') open('')
    // Concession survives intervening plays, but must never borrow the
    // branch stamp of a different game or a rewind in another tab.
    if ((changedTimeline || v.winner) && (popup === 'exit' || popup === 'abandon')) open('')
    // Let an open score drawer receive a change just like the rail.
    // Never retain a printing from a previous projection or hide a prompt.
    const score = zone?.score
    inspect(score && !v.winner && selectionView.side === v.side && !eventRewind(selectionView, v) &&
      !(decisionPrompt(v) && onMove) ? { title: zone.title, score, faces: orderedScores(v[score].scored) } : undefined)
  }
  const siteRow = useRef<HTMLDivElement>(null)
  const gestures = useBoardGestureTips(v, decisionId, siteRow, learn, seenTips)

  useEffect(() => {
    if (
      !onMove ||
      busy ||
      waiting ||
      popup ||
      focusAfter.current === undefined ||
      b.revision <= focusAfter.current.revision
    )
      return
    const { basic } = focusAfter.current
    focusAfter.current = undefined
    const active = document.activeElement
    if (!keyboardMove.current || (active !== document.body && active !== basic)) return
    // Chromium drops focus while the command is pending. WebKit can keep
    // focus on a disabled button until after this effect runs.
    if (basic?.isConnected && basic.matches(':enabled') && !basic.closest('[inert]')) {
      if (active !== basic) focusTarget(basic)
    } else document.querySelector<HTMLElement>('.discardHand, .task')?.focus({ preventScroll: true })
  }, [busy, waiting, onMove, b.revision, popup])
  useLayoutEffect(() => {
    const row = siteRow.current
    if (!row) return
    // When rejoining a wide board, start on the active run or near the centrals.
    const opening = v.turn === 0 && !review ? v.mission?.targets[0] : undefined
    const id = v.run?.replacement?.target ?? v.run?.server ?? opening ?? 'hq'
    const site = row.querySelector<HTMLElement>('[data-site="' + id + '"]')
    if (!site) return
    const rect = site.getBoundingClientRect(),
      bounds = row.getBoundingClientRect()
    if (rect.left < bounds.left || rect.right > bounds.right)
      row.scrollLeft += rect.left - bounds.left - (row.clientWidth - rect.width) / 2
  }, [])
  const site = taught && menu.targets.keys().next().value
  const guidedPile = pileOf(menu, taught)
  // A hint suggests one route. Keep the lesson visible if the learner
  // selects a different card that also has a permitted move.
  const practiceCard = instruction?.practice && chosen && actions.some(a => a.card === chosen.uid)
  const guide = useMemo((): GuidePoint | undefined =>
    taught &&
    (practiceCard && chosen.uid !== taught.card ? {}
      : instruction?.practice && !practiceHint
      ? chosen && !practiceCard ? { back: true } : {}
      : discard?.required && !chosen
      ? { hint: msg(discard.count === 1 ? 'Mark {0} card, then confirm.' : 'Mark {0} cards, then confirm.', discard.count) }
      : guidedPile
      ? { card: taught.card, hint: msg('Choose {0} in {1}', titleMessage(menu.cards.get(taught)!), msg(discardName(guidedPile))) }
      : guidePoint(v, taught, chosen, site)),
    [taught, practiceCard, instruction, practiceHint, chosen, discard, guidedPile, menu, v, site])
  // A positional shortcut can choose between breakers. A single key can
  // only use an unambiguous offer, including an inspected card's own menu.
  const full = useMemo(() => !breaks.picked.length && actions.filter(a => (a.dynamic === 'auto-pump-and-break' || (!chosen && quick && fullGrip(a))) &&
    (!chosen || a.card === chosen.uid)), [breaks.picked.length, actions, chosen, quick, fullGrip])
  const runKey = useCallback((a?: Action) => {
    if (!a || !onMove) return
    if (full && full.length === 1 && full[0] === a && !a.gripPump) return 'break' as const
    if (a.kind === 'rez' && a.card && a.card === (chosen?.uid ?? (v.window === 'approach-ice' && v.run?.ice)))
      return 'rez' as const
  }, [onMove, full, chosen, v])
  const control = useCallback((a?: Action) => ({
    'data-action': a?.key,
    'data-hint': a && a.key === advice?.action.key ? true : undefined,
  }), [advice])
  useLayoutEffect(() => {
    if (!guide || drag || busy || waiting) return
    if (document.querySelector('dialog[open]')) return reframeBoard()
    const button = document.querySelector<HTMLElement>('.table button[data-guide], .discardHand[data-guide]')
    if (!button) {
      if (instruction?.practice) reframeBoard()
      return
    }
    followLesson(button)
    if (document.activeElement === document.body || document.activeElement?.closest('.table'))
      button.focus({ preventScroll: true })
  }, [instruction?.number, taught?.key, chosen, busy, waiting, drag, b.branch, practiceHint])

  // Some centrals are introduced between the learner's actions. On a
  // small mat the last decision can leave that end of the table offscreen.
  const newestCentral = snap.lessonBoard?.findLast(s => !!centrals[s])
  useLayoutEffect(() => {
    if (!newestCentral || !snap.lessonWatch || review) return
    const title = siteRow.current?.querySelector<HTMLElement>('[data-central="' + newestCentral + '"] .sitename')
    if (title) followPlay(title)
  }, [newestCentral])

  const showSignature = !instruction && (onMove || !!review)
  const decision = useMemo(() => ({
    ...describeBoard(v, menu, chosen), signature: showSignature ? identityChoice(v) : undefined,
  }), [v, menu, chosen, showSignature])
  const { signature } = decision
  // One arrival per resolving identity. Moving between the picker, board
  // and card details (or choosing a second target) keeps the header still.
  useLayoutEffect(() => {
    if (!signature || (review && !review.playback?.forward)) return
    const surface = picking ? '.pickSheet' : '.desk'
    document.querySelector('.table ' + surface + ' [data-identity-signature]')?.setAttribute('data-reveal', '')
  }, [b.id, signature?.uid])
  const { attention, choosingSite } = decision
  const requestHint = () => {
    cancel()
    setHintStatus('loading')
  }
  // The first hint downloads the strategy code. A late response must
  // never select a card after the player moved on or dismissed the hint.
  const hintBlocked = !!(busy || waiting || snap.rewind || review || drag || zone || popup || replace || runPrompt || grip)
  useLayoutEffect(() => {
    if (hintStatus !== 'loading') return
    if (hintBlocked) return setHintStatus(undefined)
    let current = true
    void import('../../ai.ts').then(({ recommend }) => {
      if (!current) return
      setHintStatus(undefined)
      const position = { ...v, decklist: snap.decklist }
      const suggestion = recommend(position)
      const result = learning ? lessonHint(position, suggestion) : suggestion
      if (!result) return
      const face = menu.cards.get(result.action)
      const direct = document.querySelector('.arena .face[data-action="' + CSS.escape(result.action.key) + '"]')
      if (face && !direct) setSelected(face)
      if (menu.extra.includes(result.action)) setMore(true)
      setAdvice(result)
    }, () => { if (current) setHintStatus('failed') })
    return () => { current = false }
  }, [hintStatus, hintBlocked, v, snap.decklist, learning, menu])
  const lastFocusView = useRef(v)
  useLayoutEffect(() => {
    // Back from a server choice can leave the entire hand offscreen.
    // Reveal the source once, after the action panel has given back its space.
    const previous = lastFocusView.current
    lastFocusView.current = v
    const source = returnToHand.current
    returnToHand.current = undefined
    if (taught || drag || zone) return
    if (document.querySelector('dialog[open]')) {
      if (handChoice) reframeBoard()
      return
    }
    if (!chosen && source && v[side].hand.includes(source)) {
      const card = document.querySelector<HTMLElement>('.hand .face[data-uid="' + CSS.escape(source.uid) + '"]')
      if (card) return keyboardMove.current ? focusTarget(card) : followPlay(card)
    }
    const suggested = advice && document.querySelector<HTMLElement>('.table [data-hint]')
    const pile = pileOf(menu, attention || undefined)
    // Keep the threat in view until the player selects a setup ability.
    // Otherwise an optional install in the rig can pan past the ice.
    // On a short mat a breaker can also scroll the newly forced ice
    // offscreen. Keep it in view on entry, then follow ordinary actions.
    const threat = !keyboardMove.current && !review &&
      (decision.opportunity?.noBreak || encounterBranch(previous, v)?.direction === 'out') && runTarget()
    const next =
      suggested ||
      (handChoice && handChoiceTarget(motion.table.current!)) ||
      threat ||
      (choosingSite && serverChoice(siteRow.current, keyboardMove.current)) ||
      (pile && discardButton(pile)) ||
      (attention &&
        document.querySelector<HTMLElement>('.arena [data-uid="' + CSS.escape(attention.card!) + '"]')) ||
      (chosen && keyboardMove.current && document.querySelector<HTMLElement>('.commands [data-action]')) ||
      // Opening the action panel can shorten the mat under a tapped card.
      (chosen && document.querySelector<HTMLElement>('.hand .picked .face'))
    if (!next) return
    // On a short mat the title and its tab can be a screen apart.
    // Reveal the price/pile cue for touch, the focused title for keys.
    const tab = !keyboardMove.current && next.matches('.sitename, .addSite')
      ? next.closest('.site')?.querySelector<HTMLElement>('.siteVerb')
      : undefined
    if (keyboardMove.current) reveal(next)
    else followPlay(tab ?? next)
    if (keyboardMove.current && (chosen || suggested || choosingSite || attention?.kind === 'select'))
      next.focus({ preventScroll: true })
  }, [b.revision, chosen, advice, zone, quick, picking, handChoice])
  useLayoutEffect(() => {
    if (!reading) return
    // The reader shortens the mat. Keep a highlighted answer in reach,
    // or the inspected card itself when the answers are in the panel.
    const target = attention && isCardPick(attention) && attention.card
    const face = (uid: string) => document.querySelector<HTMLElement>('.arena .face[data-uid="' + CSS.escape(uid) + '"]')
    const button = (handChoice && handChoiceTarget(motion.table.current!)) || (target && face(target)) || face(reading.uid)
    // On short screens a trace reader occupies the whole mat. Leave
    // its hidden cards where they were without measuring or panning.
    if (button && getComputedStyle(button).visibility === 'visible') reveal(button, true)
  }, [reading])
  const eligible = zone?.discard && menu.piles[zone.discard]
  useEffect(() => {
    if (eligible?.size) {
      document.querySelector<HTMLElement>('dialog .eligible .face')?.focus()
    } else if (chosen && keyboardMove.current && sides.some((s) => v[s].discard.includes(chosen))) {
      // A closed dialog returns focus to its opener. Continue on the chosen copy instead.
      const control =
        document.querySelector<HTMLElement>('.commands [data-hint], .commands [data-guide]') ||
        document.querySelector<HTMLElement>('.commands [data-action]') ||
        document.querySelector<HTMLElement>('.focusCard')
      if (!choosingSite) control?.focus()
    }
  }, [zone?.faces, chosen])

  const panel = useTableEvents({
    back, setTimeMode, showPicks, requestHint,
    togglePlan: () => planAt(planning ? undefined : position),
    toggleHint: () => setHintAt(practiceHint ? undefined : decisionId),
  })
  // A same-decision update can carry newly decoded sleeve preferences.
  const cardBacks = useMemo(() => snap.cardBacks, [snap.cardBacks?.corp, snap.cardBacks?.runner])
  // The picker can close for another decision during a breach. Keep
  // only display order through that pause and discard it on rewind.
  const archivesOrder = useMemo<{ current?: ArchivesOrder }>(() => ({}),
    [motion.timeline, v.run?.server, v.run?.phase === 'breach'])
  const program = useMemo(() => tipsEnabled && (chosen ? menu.primary : actions).some(canReviewPrograms),
    [tipsEnabled, chosen, menu, actions, canReviewPrograms])
  const nextAction = live ? view.nextAction : undefined
  const preparedCard = nextAction?.card ?? (v.prepared && (v.prepare?.actions.find(a => a.key === v.prepared)?.card ?? v.prepare?.ice))
  return {
    board: useShallowStable({
      ...events,
      editor: editor?.position,
      preparedCard, nextAction, planning, turnPasses: live ? view.turnPasses : undefined,
      togglePlan: quoted ? panel.togglePlan : undefined,
      v, actions, responses, menu, installed, chosen, reading, links, lockdown, current, quick, stackCopies, groupRig, rigOrder, preview, timeline: motion.timeline, cardBacks,
      discard, selection, handChoice, decisionId, repeatOffer, followedCard, disabled: pendingRequest(!!(busy || waiting || snap.rewind)), drag, breaks, fullGrip,
      guide, taught, guidedPile: zone ? undefined : guidedPile, control, runKey, siteRow,
      archivesOrder, choosingArchives: zone?.discard === 'corp' && menu.piles.corp.size > 0,
      payCards, paymentDraft, editInstall, inspect, open, setDrag, scoreZone: zone?.score ? zone : undefined,
      memoryControls, canReviewPrograms, learnTip: learn, onJumpTip: gestures.onJumpTip,
    }),
    decision,
    lesson: useShallowStable({ tutorial, setTutorial, coaching, tip, instruction, scripted, practiceHint, toggleHint: panel.toggleHint }),
    options: useShallowStable({ detailedLog, setDetailedLog, timeMode, setTimeMode: panel.setTimeMode, advice, hintStatus,
      requestHint: panel.requestHint, more, setMore }),
    picker: {
      picks, picking, decisionId, eligible, showPicks: panel.showPicks,
      grip,
      closeGrip: () => setGrip(undefined),
    },
    popup, zone, replace, setReplace, runPrompt, covered, keyboardMove, motion, busy, onMove, opponentPace, back: panel.back,
    tips: {
      used: usedTips,
      ready: tipsEnabled && !busy && !waiting && !popup && !zone && !replace && !runPrompt && !drag,
      program,
      menu: inspected.current.distinct,
      inspected: inspected.current.last,
      jumps: gestures.jumps,
      run: gestures.runDrag,
    },
  }
}

export type TableControls = ReturnType<typeof useTableControls>
export type BoardControls = TableControls['board']
