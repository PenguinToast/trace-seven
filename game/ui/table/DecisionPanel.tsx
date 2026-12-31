import { decisionHint, decisionPrompt } from './prompts.ts'
import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import { pending as pendingRequest, visibleLimit } from '../disabled.ts'
import { abilityGroups } from './AbilityGrid.tsx'
import { eventRef } from '../../engine/eventWindow.ts'
import { UnavailableButton, UnavailableDetails, unavailableKey, useUnavailable } from '../cards/Unavailable.tsx'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { english, msg } from '../../engine/messages.ts'
import { damage } from '../../engine/logMessages.ts'
import { isDeclineRestMode } from '../../engine/gameplayMessages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { IceCascade, useIceCascade } from './Cascade.tsx'
import { PsiPanel, PsiResult } from './PsiPanel.tsx'
import type { Feedback } from './ChangeFeedback.tsx'
import { memo, useCallback, useId, useLayoutEffect, useMemo, useRef } from 'react'
import { useShallowStable, useTableEvents } from './useTableEvents.ts'
import { IncomingDamage } from './DamageFeedback.tsx'
import { MatchButton } from './TablePreferences.tsx'
import { FundingPanel } from './FundingPanel.tsx'
import { TracePanel } from './TracePanel.tsx'
import { amountOffers } from './amountOffers.ts'
import { AmountChoices } from './AmountChoices.tsx'
import { EffectSplit } from './EffectSplit.tsx'
import { splitOffers } from './splitOffers.ts'
import { AccessCard, AccessCommands, AccessReceipt, AccessTicks, accessCommand, accessLabel, useAccessScan, type AccessCopy } from './AccessCard.tsx'
import { accessNotes } from './accessNotes.ts'
import { PanelCommand, UnavailableProgress } from './PanelCommand.tsx'
import { AbilityButton, CopyBadge, readSource } from './AbilityButton.tsx'
import { buttonTerms } from './buttonTerms.ts'
import { breakPrevention, firingChoices } from './subroutineChoices.ts'
import { BreakExceptions, BreakPreventionChoices, FiringChoices, PendingBreak } from './SpecificBreakChoices.tsx'
import { blockedEncounterOffers, encounterOffers, manualEncounterOffer, preventionMenu } from './encounterOffers.ts'
import { panelAbilitySources, printedAbility, sharedAbilitySource, simpleConfirmation } from './abilitySources.ts'
import { UpfrontEffects, upfrontPair } from './UpfrontEffects.tsx'
import { DamageChoices } from './DamageChoices.tsx'
import { BreakOffers, IceStats, Subroutines, SubStatus } from './Subroutines.tsx'
import { quotedBreak, splitPrice } from './breakPayment.ts'
import { InlinePrice } from './BreakPayment.tsx'
import { ambushAsset, board, cardMenu, cardRows, earlyChoicePass, isMovementDecision, isCardPick, panelActions, targetSite } from './board.ts'
import { actionHelp, ActionWithTip } from './ActionReason.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { cardStats, readingFace, seenStatus } from '../cards/cardStats.ts'
import { TokenSummary } from '../cards/CardTokens.tsx'
import { AbilityLimitDetails, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { HostButton, hostedStatus } from './HostedCards.tsx'
import { EffectLabel, EffectStep, needsEffectStep, ResolvedEffect, effectHint, effectSlots } from './EffectChoices.tsx'
import { QueuedOrder, ReactionPath, ReactionOption, orderDescription, orderHeading, repeatedOffer } from './Reaction.tsx'
import { TriggerQueue } from './TriggerQueue.tsx'
import { sourceChoices } from './duplicateGroups.ts'
import { IdentitySignature } from './IdentitySignature.tsx'
import { ChoiceOffer } from './ChoiceOffer.tsx'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { cardLabel, compactName, identityName, originalIdentityName, titleMessage } from '../cards/names.ts'
import { movementDestination } from './runWindows.ts'
import { cardLocations, sourceDetails, zoneLabel } from './choiceLabels.ts'
import { quickAbility } from './cardIntent.ts'
import { commandLabels } from './commandLabels.ts'
import { PickProgress, PickSteps } from '../cards/PickProgress.tsx'
import { InstallPreference } from './InstallPreference.tsx'
import { InstallReviewButton } from './InstallPick.tsx'
import { ProgramBill } from './ProgramInstall.tsx'
import { cards } from '../../catalog.ts'
import { sparring } from '../../lists.ts'
import { sameJson } from '../storage.ts'
import { matchOpponent } from '../../matchSearch.ts'
import { playerSeat } from './playerSeat.ts'
import type { Action } from '../../types.ts'
import { OpponentStatus } from './OpponentStatus.tsx'
import { ChoiceNotice, earlyChoiceHelp, movementHelp } from './PriorityChoice.tsx'
import { CardOption } from './CardOption.tsx'
import { PrepareResponse } from './PrepareResponse.tsx'
import { KeptPasses, PendingAction, PlanningHeader, useTurnShortcut } from './TurnShortcuts.tsx'
import { Glyph } from '../icons.tsx'
import { useBoardReferences } from './useBoardReferences.ts'
import { useRunTether } from './runTether.ts'
import { LessonContent, LessonText } from './LessonText.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { OpenHand } from './OpenHand.tsx'
import { TurnJump } from './BoardJumps.tsx'
import { ClickReadout, DiscardShortcuts } from './SeatResources.tsx'
import { BasicActions } from './BasicActions.tsx'
import { basicOffers } from './basicOffers.ts'
import { canBuffer } from './repeatAction.ts'
import { LessonReading } from './ReadingButton.tsx'
import { Readout } from './Readout.tsx'
import { Icon, richText, title as printedTitle } from '../shared.tsx'
import { LogRecap, useLogRecap } from './LogRecap.tsx'
import { OpponentPlay, RecentLog } from './matchLog.tsx'
import { TableTalk, useChatDock } from './tableTalk.tsx'
import { ViewerCount } from './ViewingLinks.tsx'
import { ReviewControls } from './Review.tsx'
import { step } from '../../engine/timing.ts'
import { decisionMessage, passHelp, progression } from '../../decisionLabels.ts'
import { capitalize, useFaceArt, here, priceLabel, spec } from './presentation.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import { ShortcutGuide } from './Shortcuts.tsx'
import type { Shortcut } from './shortcuts.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'
import { PuzzleDesk } from '../puzzles.tsx'
import './tableTools.css'

function actionShortcut(a: Action): Shortcut | undefined {
  if (a.kind === 'credit' || a.kind === 'draw') return a.kind
  if (a.kind === 'end-turn') return 'end'
  if (a.kind === 'jack-out' || (a.pickPurpose === 'jackOut' && a.answer)) return 'jack'
}

type Props = {
  pendingHand?: boolean
  keyboard: TableShortcuts
  match: TableProps
  changes: Feedback
  controls: Pick<TableControls, 'motion' | 'board' | 'popup' | 'decision' | 'lesson' | 'options' | 'picker' | 'covered' | 'busy' | 'onMove' | 'back' | 'opponentPace'>
}

// Menus, tip claims and full log requests have separate lifetimes from
// the current decision. Pass only the state the desk actually displays.
function useDeskProps({ match, controls, changes, keyboard, pendingHand }: Props) {
  const { snap, chapter, waiting, review, puzzle, editor, opponentOnline, viewingControls } = match
  const { board, decision, lesson, options, covered, busy, onMove, back } = controls
  const { picks, showPicks } = controls.picker
  const { latest, liveStep, incoming } = changes
  const { retry } = useTableEvents({ retry: () => match.retry?.() })
  return {
    keyboard, pendingHand,
    match: useShallowStable({ snap, chapter, waiting, review, puzzle, editor, opponentOnline, viewingControls,
      retry: match.retry && retry, command: !!match.command, navigation: !!match.navigation, warning: match.navigation?.warning }),
    controls: useShallowStable({ pull: controls.motion.pull, aside: controls.motion.aside, accessView: controls.motion.accessView, board, decision, lesson, options, covered, busy, onMove, back, picks, showPicks,
      opponentPace: snap.opponentSteps === 'paused' ? controls.opponentPace : undefined,
      logOpen: controls.popup === 'log' }),
    changes: useShallowStable({ latest, liveStep, incoming, log: changes.log }),
  }
}

export function DecisionPanel(props: Props) {
  return <Desk {...useDeskProps(props)} />
}

const Desk = memo(DecisionDesk)

function DecisionDesk({ match, controls, changes, keyboard, pendingHand }: ReturnType<typeof useDeskProps>) {
  const language = useLanguage()
  const { t, title, locale, text, translate } = language
  const faceArt = useFaceArt()
  const cardArt = useCardArt()
  const { snap, waiting, command, retry, review } = match
  const { brief: b } = snap
  const { covered, busy, onMove, back } = controls
  const { instruction, scripted, tip, practiceHint, toggleHint } = controls.lesson
  const { more, setMore, advice, hintStatus, requestHint } = controls.options
  const hintLabel = hintStatus ? t('Hint') + ' · ' + t(hintStatus === 'loading' ? 'Loading…' : 'Retry')
    : t(advice ? 'Hide hint' : 'Hint')
  const draft = controls.board.selection
  const { picks, showPicks } = controls
  const { priority, phase, stage, focus, attention, choosingSite, pointer, pileCues, opportunity } = controls.decision
  const hasCue = !!pointer || pileCues.length > 0
  const {
    v, responses, chosen, guide, taught, menu, preview, control,
    pressed, select, cancel, open, planning, togglePlan, nextAction, turnPasses,
  } = controls.board
  const openLog = useCallback(() => open('log'), [open])
  const desk = useRef<HTMLElement>(null)
  const sweep = useIceCascade(v, controls.board.timeline)
  const chat = useChatDock()
  const dockChat = chat.layout === 'chat' && !review && (snap.spectator ? snap.allowSpectatorChat : command && b.room)
  const keepLog = (chat.layout === 'log' || chat.layout === 'chat') && !review && !snap.spectator
  const references = useBoardReferences(desk, v, chosen?.uid ?? taught?.card ?? advice?.action.card ?? attention?.card, snap.openHands && !review)
  const prose = (s: string) => <LessonText references={references}>{s}</LessonText>
  const cascade = !chosen && v.cascades?.at(-1)
  const discardOnly = !planning && !instruction && !!controls.board.discard && !controls.board.actions.length && !chosen
  const livePlayer = !!command && !review && !snap.spectator && !v.winner
  const prompt = decisionPrompt(v)
  const turn = livePlayer && onMove && v.phase === 'action' && !v.run && !prompt && !discardOnly
  const turnOffers = turn && !chosen ? basicOffers(v, menu.primary) : undefined
  // Introduce the ordinary buttons when one of them is the next step.
  const basicTurn = !!turnOffers && (!instruction || !!(turnOffers.credit || turnOffers.draw || turnOffers.third))
  // Keep the balances beside the decision throughout a run, even during card inspection.
  const offers = basicTurn ? turnOffers : livePlayer && !instruction && v.run ? basicOffers(v, []) : undefined
  const availableList = guide && !instruction?.practice && !basicTurn
    ? guide.action
      ? board(v, v.actions, chosen, true).primary.filter((a) => a === taught || (!snap.openHands && !a.secondary))
      : []
    : more
    ? [...menu.primary, ...menu.extra]
    : menu.primary
  const movement = livePlayer && !instruction && !chosen && v.movementChoice
  const moving = !!movement && onMove && isMovementDecision(v)
  const early = livePlayer && !instruction && !chosen && v.earlyChoice
  const decidingEarly = !!early && onMove && !!earlyChoicePass(v)
  // A visible shortcut gives the player a second choice even if the
  // engine has offered only one command. Count what we actually render.
  const shortcut = useTurnShortcut(controls.board, keyboard, !!onMove && !decidingEarly && !review && !scripted && !instruction)
  // The practice picker sends a complete break plan. The raw ability on
  // an inspected breaker would open a separate target prompt instead.
  const commands = instruction?.practice && chosen
    ? availableList.filter(a => !a.breakQuote)
    : basicTurn && offers
    ? availableList.filter(a => a !== offers.credit && a !== offers.draw && a !== offers.third)
    : availableList
  const { breaks } = controls.board
  const quickActions = !guide && !advice && !chosen && !decidingEarly && controls.board.quick && v.run
    ? [...menu.cards.keys()] : []
  const quickOffers = quickActions.filter(a => a.dynamic === 'auto-pump-and-break' || controls.board.fullGrip(a) ||
    manualEncounterOffer(v, a) ||
    ((a === opportunity?.source || opportunity?.noBreak || v.window === 'encounter-ice') && quickAbility(v, a, 'ability')))
  const panelOffers = !guide && !decidingEarly && v.window === 'encounter-ice'
    ? commands.filter(a => a.card && a.id && !a.trigger && !a.cardPick && !a.playWarning &&
      !a.costExplanation && printedAbility(a))
    : []
  const offer = !chosen && picks?.offer
  const { encountered, trace, manual, picker, selecting, list } = panelActions(v, commands, {
    chosen, guided: !!guide && !instruction?.practice, automaticPicks: picks?.automatic || !!offer,
    breakOffers: breaks.offers.length, picked: breaks.picked.length, fullBreaks: !!(quickOffers.length || panelOffers.length), advice: advice?.action,
  })
  const paidSub = manual.find(a => a.paidSub)?.paidSub
  const skipBreak = paidSub && focus && list.length === 1 && list[0].answer === false
    ? msg(paidSub.skipRepeats ? 'Skip for this break' : 'Skip this time') : undefined
  const funding = !chosen && !guide ? v.funding : undefined
  const psi = !chosen && !guide ? v.psiBid : undefined
  const batch = changes.latest
  const result = batch?.rows.findLast(r => r.psi)?.psi
  // Mark only the first appearance. Inspection and silent priority passes
  // can remount the panel without changing the revealed bids.
  useLayoutEffect(() => {
    if (result && (batch.mode === 'live' || review?.playback?.forward)) {
      desk.current?.querySelector('.psiResult')?.setAttribute('data-reveal', '')
    }
  }, [result])
  const incoming = !chosen && v.incomingDamage
  const sub = trace && cascade && cascade.ice.uid === trace.uid && !cascade.standalone
    ? cascade.rows.findIndex(r => r.status === 'resolving') : -1
  const our = v[v.side]
  const clicksLeft = locale === 'en' ? our.clicks + (our.clicks === 1 ? ' click left' : ' clicks left')
    : t('Clicks left') + ' · ' + our.clicks
  const opening = onMove && v.phase === 'mulligan' && !chosen && !review && !b.chapter && !b.room && snap.decklist
    ? Object.values(sparring).find(d => d.identity === our.identity.id && sameJson(d.cards, snap.decklist))
    : undefined
  const liveSubs = encountered?.subs?.filter((s) => !s.broken && !s.fired).length
  const reading = guide?.back ? undefined : instruction?.reading
  const print = focus && readingFace(focus)
  const access = v.phase === 'access' && !chosen && !!focus?.id && focus.uid === v.focus?.uid
  const originalHint = decisionHint(v)
  const notes = access && !review ? accessNotes(v, originalHint) : undefined
  const pickHint = notes ? notes.hint : originalHint
  const reveal = useAccessScan(controls.accessView, controls.board.timeline, access, controls)
  const cascadeFocus = cascade && focus?.uid === cascade.ice.uid && !access
  const signature = !chosen ? controls.decision.signature : undefined
  const identityFocus = signature && focus?.uid === signature.uid
  const focusSide = !chosen ? undefined : chosen.uid === v.corp.identity.uid ? 'corp'
    : chosen.uid === v.runner.identity.uid ? 'runner' : undefined
  const inspectingSeat = focusSide && playerSeat(match, focusSide, t)
  const repeatTitle = (signature && prompt && english(prompt) === originalIdentityName(printedTitle(signature))) ||
    (focus && (access || (!prompt && focus.uid === encountered?.uid)))
  const opponentMove = !onMove && !review && !v.winner && !instruction && !chosen
  const pace = livePlayer && !onMove && !instruction && !snap.botError ? controls.opponentPace : undefined
  const showStage = !skipBreak && (!opponentMove || encountered?.id || (snap.spectator && prompt)) &&
    (!basicTurn || !!instruction) && (!review?.playback || v.winner || prompt || encountered)
  const retryEncounter = b.lesson === 'runnerTerms' && snap.independent && snap.undo && livePlayer &&
    onMove && !chosen && !v.run && v.phase === 'action' &&
    v.cascades?.some(c => c.rows.some(row => row.effects?.some(effect => effect.kind === 'endRun')))
  const coaching = tip && <p className="cue" key={JSON.stringify(['cue', locale, tip])}>{
    typeof tip === 'string' ? prose(tip)
      : <LessonContent references={references} source={english(tip)}>{language.parts(tip)}</LessonContent>
  }</p>
  const coach = !chosen && !advice && coaching
  const canPrevent = !chosen && !guide && !instruction && !review && onMove && focus?.id
  const prevention = canPrevent && preventionMenu(list, v.incomingDamage)
  const protect = canPrevent && breakPrevention(encountered, list)
  const preventing = prevention || protect
  const exceptions = !guide && !instruction && chosen && picker && commands.length > 0 &&
    commands.every(a => a.card === chosen.uid && a.exceptSub !== undefined && a.terms?.cost && picker.subs?.[a.exceptSub])
  const damageIce = incoming && cascade && !cascade.complete && cascade.ice.id === incoming.source &&
    cascade.rows.some(r => r.status === 'resolving') ? cascade.ice : undefined
  // Accessed and hosted ice have no tile of their own on the mat.
  // Keep the public face available to the waiting seat and spectators.
  const waitingIce = opponentMove && !prompt && !focus && encountered?.id &&
    (damageIce ? encountered.uid === damageIce.uid && encountered.id === damageIce.id
      : (encountered === v.run?.temporaryIce || encountered.hostedState) && v.phase === 'encounter-ice') ? encountered : undefined
  const damageHeading = !!damageIce && (!!prevention || !!waitingIce)
  const firing = damageIce && encountered?.uid === damageIce.uid && cascade && !cascade.standalone
    ? encountered.subs?.[cascade.rows.findIndex(r => r.status === 'resolving')] : undefined
  const inlineHeader = v.window === 'encounter-ice' && encountered?.id && !chosen && !instruction && !opponentMove && !manual.length && !prompt &&
    (!focus || encountered.uid === focus.uid) && !cascadeFocus ? encountered : undefined
  const disabled = pendingRequest(!!waiting || busy || !!snap.rewind)
  const ordering = list.some(a => !!a.trigger)
  // Use the deciding seat's visible source regardless of how the player answers.
  const compactSource = !!focus?.id && (decidingEarly || v.pickGroup || incoming || v.phase === 'choice' || offer) &&
    !ordering && !signature && !trace && !funding && !psi && !chosen && !access && !opponentMove && !instruction && !review && !waiting
  // Keep the step in place while the learner picks a destination or
  // confirms a play. The card and its counters are still one tap away.
  const lessonSource = instruction && !guide?.back && focus && !access && !cascadeFocus && reading?.card !== focus.id
  const effects = !guide && !chosen ? v.effectChoices : undefined
  const repeated = compactSource ? repeatedOffer(v, list) : undefined
  const pending = ordering ? list.filter(a => a.trigger) : list
  const queue = ordering && !chosen && !guide && pending.every(a => a.id && a.card)
  // Submitting an order requires a key for every trigger, including
  // interchangeable copies. Joint declines stay outside the sequence.
  const fold = !chosen && !guide && !advice && !(queue && v.reaction?.order)
  const { shown, counts } = sourceChoices(list, fold ? v.interchangeable : undefined)
  const origins = panelAbilitySources(v, list)
  const locations = ordering || chosen || origins.size || preventing ? cardLocations(v) : undefined
  const actionFace = (a: Action) => menu.cards.get(a) ?? locations?.get(a.card ?? '')?.face ?? { id: a.id, uid: a.card ?? '' }
  const layout = !guide && !instruction && !ordering && (chosen || (!picker && !offer && !picks))
    ? cardMenu(v, shown, chosen) : undefined
  const unavailable = useUnavailable(chosen)
  const duplicateHint = v.pickHintMessage && unavailable.some(a => sameJSON(a.reason, v.pickHintMessage))
  const firingRows = !chosen && firingChoices(encountered, shown)
  const commandsShown = firingRows ? shown.filter(a => !firingRows.some(row => row.action === a))
    : draft?.keys.length ? list.filter(a => a.mode !== 'decline') : ordering ? list : shown
  // Only relocate an offered, ordinary command. Card answers, combined
  // shortcuts and warnings stay with the choices they describe.
  const advance = livePlayer && onMove && !chosen && !guide && !instruction && !prompt
    ? commandsShown.find(a => progression(v, a, priority) === 'ordinary') : undefined
  const progressDock = !!advance || !!pace || (livePlayer && !!v.run && !guide && !instruction)
  const balances = offers || (progressDock && basicOffers(v, []))
  // Panel filters produce a fresh list even when the underlying offer hasn't
  // changed. Reuse its amount index while inspecting a card or resizing.
  const completeChoices = !chosen && !guide && !advice && !instruction && !preventing && !offer &&
    v.phase === 'choice' && commandsShown.length === v.actions.length &&
    (commandsShown.every((a, i) => a === v.actions[i]) ? v.actions : commandsShown)
  const amounts = useMemo(() => completeChoices && amountOffers(v, completeChoices), [v, completeChoices])
  const split = !b.puzzle && !match.puzzle && !match.editor && !scripted && !review &&
    completeChoices && splitOffers(v, completeChoices)
  // Even one activation with terms shows the effect, costs and consequences.
  // Keep the print for basic plays and for expend, where the player may
  // install the card instead. The heading always opens the full card.
  const showPrint = !layout || (layout === 'actions' && commandsShown.length + unavailable.length <= 1 &&
    !commandsShown.some(a => a.terms && printedAbility(a) && a.kind !== 'expend') &&
    !unavailable.some(a => !a.kind))
  // Keep explanations reachable outside a disabled fieldset.
  // Only a card showing one executable, bufferable ability may take
  // another press while waiting. Leave its disabled siblings in place.
  const only = chosen && commandsShown.length === 1 ? commandsShown[0] : undefined
  const repeatable = only?.kind === 'ability' && only.card === chosen?.uid && canBuffer(v, only) ? only : undefined
  const acceptingRepeat = repeatable && controls.board.repeatOffer === repeatable
  const commandsDisabled = pendingRequest(pendingHand) || (!acceptingRepeat && disabled) || visibleLimit(selecting, 'selection')
  const separate = !!commandsDisabled
  const inline = advance ? commandsShown.filter(a => a !== advance) : commandsShown
  const rows = chosen && !separate ? cardRows(inline, unavailable) : effectSlots(effects, inline)
  // Each quantity has a distinct number. Only the always-visible buttons
  // need duplicate labels. Translate the selected amount when it's shown.
  const visibleLabels = amounts ? amounts.alternatives : shown
  const labels = commandLabels(v, visibleLabels, chosen, controls.board.editInstall, language, !!layout)
  // Keep the whole set of answers in the same format, including a custom skip.
  const answers = layout === 'effects' ? new Map(visibleLabels.map(a => [a, labels(a)])) : undefined
  const plainAnswers = answers && [...answers.values()].every(({ option }) =>
    !option || !(option.icon || option.cost || option.gain || option.detail))
  const cardHeading = layout && focus && !compactSource && !signature && !cascadeFocus
  // Keep source and target separate. Reuse an existing inspectable heading
  // only when every ability under it belongs to that physical card.
  const heading = signature || ((compactSource || cardHeading || chosen) && focus) || undefined
  const sources = commandsShown.flatMap(a => {
    if (panelOffers.includes(a)) return []
    const f = origins.get(a)
    return f ? [f] : []
  })
  const shared = !ordering && !preventing && !access && !guide && !opponentMove && !counts?.size &&
    sharedAbilitySource(heading ? [heading, ...sources] : sources)
  const sharedFace = shared && (locations?.get(shared.uid)?.face ?? shared)
  // Merge the generic board cue only when the panel identifies the source
  // and every eligible host is highlighted. Other routes need their own cue.
  const hostPrompt = heading && !chosen && !guide && pointer?.key === 'Choose a highlighted card' &&
    !picks?.automatic && picks?.items.length && picks.items.every(({ a }) =>
      a.pickPurpose === 'hostOnIce' && menu.cards.has(a))
    ? msg('Choose highlighted ice as the host') : undefined
  const targetPrompt = hostPrompt ?? picks?.prompt
  const headingCopy = heading && !repeated?.copies ? locations?.get(heading.uid)?.copy : undefined
  const pair = !chosen && upfrontPair(focus?.id, commandsShown)
  const genericEffect = layout === 'effects' && (repeatTitle || !prompt ||
    (focus && prompt?.key === '@card' && english(prompt) === printedTitle(focus)))
  const amountPrompt = amounts && genericEffect && !targetPrompt && !ordering && !v.winner && amounts.heading()
  const { full: fullBreaks, other: runAbilities } = encounterOffers(
    panelOffers.filter(a => list.includes(a)), quickOffers, controls.board.fullGrip, !!chosen, liveSubs ?? 0)
  const runnerIce = livePlayer && onMove && !guide && !instruction && !advice && !chosen &&
    v.side === 'runner' && v.window === 'encounter-ice' && !prompt && encountered?.subs?.length
    ? encountered : undefined
  const encounterList = picker ?? runnerIce
  const blocked = runnerIce && controls.board.quick ? blockedEncounterOffers(v, runnerIce) : []
  const represented = (uid?: string) => blocked.some(b => b.face.uid === uid)
  const windowAction = !guide && !advice && !picker && !decidingEarly && opportunity?.source &&
    !represented(opportunity.source.card) && !fullBreaks.some(a => a.card === opportunity.source?.card) &&
    !runAbilities.includes(opportunity.source) && opportunity.source
  const source = windowAction && menu.cards.get(windowAction)
  const windowTools = !guide && !advice && !picker && opportunity?.tools?.filter(f =>
    !represented(f.uid) && !runAbilities.some(a => a.card === f.uid))
  const reviewAtIce = chosen && priority && list.length > 0 && encountered?.rezzed && chosen.uid !== encountered.uid
  const nextTool = breaks.picked.length ? (breaks.sources.length === 1 ? breaks.sources[0] : undefined)
    : windowAction || (attention?.pickVerb || attention?.dynamic === 'auto-pump-and-break' ? attention : undefined)
  const runnerTool = onMove && priority && !guide && !review && v.side === 'runner'
    ? (reviewAtIce ? chosen.uid : nextTool?.card) : undefined
  useRunTether(runnerTool, encountered?.uid, !!chosen, controls.board.timeline, snap.brief.revision)
  const approach = onMove && !review && !scripted && !instruction && controls.board.actions.find(a =>
    a.passOnApproach && (!chosen || a.card === chosen.uid))
  const destination = list.some(a => a.kind === 'jack-out') ? movementDestination(v, !!approach) : undefined
  // A page translator can group the words and links of a prompt under
  // one new parent. Replace changed prose at its block boundary, leaving
  // the live region, decision controls and unchanged help targets mounted.
  const stagePrompt = v.winner || instruction || ordering ? undefined
    : targetPrompt ? { message: targetPrompt, source: english(targetPrompt) }
    : genericEffect || pair ? undefined
    : prompt ? { message: prompt, source: english(prompt) }
    : encountered?.id ? { message: titleMessage(encountered), namesOnly: true }
    : destination ? { message: destination.heading }
    : v.run || priority ? { message: phase, source: english(phase) }
    : undefined
  const movementHeading = moving ? translate(destination?.heading ?? phase) : undefined
  const rez = approach && approach.kind === 'rez' ? approach : undefined
  const rezIce = rez && v.servers.find(s => s.id === v.run?.server)?.ice.find(f => f.uid === rez.card)
  const passDestination = rezIce ? msg('Next · Runner encounters {0}', titleMessage(rezIce)) : destination?.pass
  const passDestinationId = useId()
  const approachLabel = rez ? [t('Rez & pass'), priceLabel(rez)].filter(Boolean).join(' · ') : t('Approach & pass')
  const passDescription = moving ? t(movementHelp)
    : priority && [t(passHelp), priority.detail && translate(priority.detail)].filter(Boolean).join(' ')
  const respondHint = t('Take priority before the next click, or use a highlighted card directly. If your opponent held priority, they go first.')
  const holdHint = t(v.holding
    ? 'A pause is set for your next chance to act. Select again to cancel.'
    : 'Pause once at your next chance to act, even if Smart would skip it.') +
    (keyboard.binding('hold') ? ' (' + keyboard.keys.hold + ')' : '')
  function btn(a: Action, copy?: AccessCopy, first?: Action, amountLabel?: string, main?: boolean) {
    const toggle = draft && isCardPick(a)
    const override = togglePlan && a.kind === 'continue' ? 'Pass priority'
      : toggle && (draft.blocked(a) ? 'Deselect another card first' : draft.picked(a) ? 'Deselect' : undefined)
    const repeatedLabel = skipBreak ?? repeated?.label(a)
    const custom = amountLabel ?? (override ? t(override) : repeatedLabel && translate(repeatedLabel))
    const { label, spoken, option, trigger } = custom
      ? { label: custom, spoken: custom, trigger: undefined, option: answers && { verb: custom, creditGain: false } }
      : answers?.get(a) ?? labels(a)
    const caption = option && !plainAnswers ? <CardOption option={option} /> : richText(label)
    const tool = a.accessSource && cards[a.accessSource]
    // AccessCommands supplies a badge and live counters for each copy.
    // The generic choice label would repeat both after the payment.
    const accessVerb = copy && a.pickVerb ? translate(a.pickVerbMessage ?? msg(catalogKey(a.pickVerb))) : label
    const route = accessCommand(a, reveal, accessVerb, v.actions.length === 1, language)
    if (route && counts?.has(a)) route.title = display(route.title + ' ×' + counts.get(a))
    const row = effects?.rows.find(r => r.mode === a.mode)
    const left = incoming && a.pickPurpose === 'preventDamage' && typeof a.mode === 'number'
      ? incoming.amount - a.mode : undefined
    const description = a.trigger && orderDescription(a, actionFace(a), language)
    const payment = a.dynamic === 'auto-pump-and-break' && quotedBreak(a).payment
    const hint = payment ? text(translate(splitPrice(payment)))
      : a.earlyAnswer ? [effectHint(row, language), t(earlyChoiceHelp)].filter(Boolean).join(' ')
      : a.kind === 'continue' || (moving && a.kind === 'jack-out') ? passDescription
      : left != null ? t('{0} incoming', { 0: left })
      : a.emptyPurge ? t('No virus counters to remove or purge abilities to trigger.')
      : copy?.hint ? copy.hint
      : a.access && a.poolAfter !== undefined ? t('Pool after payment, before other effects.')
      : effectHint(row, language)
    const docked = a === advance
    const progress = docked ? 'ordinary' : progression(v, a, priority)
    const fires = progress === 'fire'
    const help = actionHelp(language, a)
    const caution = !!a.playWarning && !help?.warning
    const origin = origins.get(a)
    if (origin) {
      const spot = locations?.get(origin.uid)
      const face = spot?.face.id === origin.id ? spot!.face : origin
      const count = counts?.get(a)
      const number = count || (repeated?.copies && origin.uid === focus?.uid) ? undefined : copy?.number ?? spot?.copy
      const sourceName = compactName(face, title(face))
      const context = description && !number ? trigger : undefined
      const name = context ? label : sourceName + (count ? ' ×' + count : '')
      const spokenName = name + (number ? ' #' + number : '')
      const terms = a.terms && buttonTerms(a.terms)
      const effect = description || (tool && route ? route.detail : payment ? t('Break all') :
        custom || option?.verb || (terms ? translate(terms.effect) : printedAbility(a) ? language.label(a) : label))
      const cost = option?.cost ?? (terms?.cost && translate(terms.cost))
      const details = [copy?.detail, description && number && sourceDetails(v, face, language),
        option?.gain, option?.detail ?? (terms?.detail && translate(terms.detail)),
        option?.warning ?? (a.playWarningMessage && translate(a.playWarningMessage)), left != null && hint]
        .filter(Boolean).join(' · ')
      // Keep this button mounted between successive paid breaks. WebKit
      // clamps the rows' scroll offset if the footer briefly disappears.
      const key = skipBreak ? 'skip:' + face.uid : a === repeatable ? 'ability:' + face.uid : a.key
      const use = <AbilityButton key={key} controls={controls.board} face={face} name={sourceName}
        {...context} count={context ? undefined : count} copy={number} shared={!!shared && shared.uid === face.uid}
        verb={first ? richText(language.label(first)) : row ? <EffectLabel row={row}>{richText(effect)}</EffectLabel> : richText(effect)}
        price={payment ? <InlinePrice payment={payment} /> : cost && <strong>{richText(cost)}</strong>}
        detail={details && richText(details)}
        {...control(a)} {...keyboard.button(controls.board.runKey(a) ?? actionShortcut(a))}
        {...here(guide?.action === a.key)}
        data-skip={(a.pickPurpose === 'mode' && a.mode === 'decline') || isDeclineRestMode(a.mode) || undefined}
        data-kind={a.kind} data-access={a.access} data-access-tool={!!tool || undefined}
        data-trash={terms?.cue === 'trash' || terms?.cue === 'remove' || undefined}
        data-caution={caution || undefined}
        aria-label={text([spokenName, effect, payment ? spoken : cost, details].filter(Boolean).join(' · '))}
        aria-description={help?.description ?? hint} aria-haspopup={help?.warning ? 'dialog' : undefined}
        disabled={visibleLimit(!!guide && !instruction?.practice && a !== taught, 'selection')}
        onClick={e => { if (e.detail < 2 || controls.board.repeatOffer === a) pressed(a.key) }} />
      return help ? <ActionWithTip key={key} help={help} ability>{use}</ActionWithTip> : use
    }
    // The numeric preview keeps one button while the offered key changes.
    // Its parent is already keyed by decision.
    // Replacing the bottom command can clamp WebKit's scroll position
    // even if the replacement takes exactly the same space.
    const buttonKey = main ? 'amount' : docked ? 'advance' : fires && encountered ? 'fire:' + encountered.uid : a.key
    const binding = fires ? 'fire' : progress === 'ordinary' ? 'pass' : controls.board.runKey(a) ?? actionShortcut(a)
    const singlePress = !docked && (moving || decidingEarly || layout || fires || a.playWarning || row?.warning)
    const button = (
      <PanelCommand
        tone={
          fires || caution || a.kind === 'jack-out'
            ? 'warn'
            : main ? 'primary' : option || docked ? undefined : a.kind === 'dynamic-ability' ||
              a.access === 'steal' ||
              ['keep', 'score', 'steal'].includes(a.kind) ||
              (!offer && !hasCue && !choosingSite && list.length === 1 && !a.emptyPurge &&
                !shortcut && !(basicTurn && offers?.credit)) ||
              (a.kind === 'continue' && (v.phase === 'movement' || liveSubs === 0))
            ? 'primary'
            : undefined
        }
        key={buttonKey}
        {...control(a)}
        {...keyboard.button(binding)}
        data-progress={docked || fires ? progress : undefined}
        data-kind={a.kind}
        data-completion={a.mode === 'done' || undefined}
        data-gain={plainAnswers && option?.creditGain || undefined}
        data-skip={isDeclineRestMode(a.mode) || undefined}
        data-caution={caution || undefined}
        data-empty-purge={a.emptyPurge}
        title={hint}
        aria-description={help?.description ?? (description ? text(description) : hint)}
        aria-haspopup={help?.warning ? 'dialog' : undefined}
        data-access={a.access}
        data-access-tool={!!tool || undefined}
        data-preview={tool ? cardArt(tool.art) : a.id ? faceArt(actionFace(a)) : undefined}
        aria-label={text(route ? [route.title, route.detail, copy?.detail && !route.detail.includes(copy.detail) && copy.detail].filter(Boolean).join(' · ') : spoken)}
        {...here(guide?.action === a.key)}
        disabled={visibleLimit((!!guide && !instruction?.practice && a !== taught) || (toggle && draft.blocked(a)), 'selection')}
        {...preview.link(targetSite(a), a.card ?? a.accessUid)}
        onClick={(e) => { if (e.detail < 2 || !singlePress) pressed(a.key) }}
      >
        {a.kind === 'credit' ? <Icon name="credits" /> : a.kind === 'draw' ? <Icon name="deck" /> : null}
        {description ? <ReactionOption label={label} description={description}
          identity={a.id && cards[a.id].type === 'identity' ? language.title(actionFace(a)) : undefined} />
        : left != null ? (
          <span>{richText(label)}<small data-risk={left > v.runner.hand.length || undefined}>{hint}</small></span>
        ) : row ? <EffectLabel row={row}>{caption}</EffectLabel> : copy ? (
          <span className="accessCopy"><b>#{copy.number}</b>{copy.detail && <span>{richText(copy.detail)}</span>}</span>
        ) : route ? (
          <span className="accessRoute"><b>{richText(route.title)}</b>{richText(route.detail)}</span>
        ) : caption}
      </PanelCommand>
    )
    return help ? <ActionWithTip key={buttonKey} help={help}>{button}</ActionWithTip> : button
  }
  const puzzle = match.puzzle && !review && (
    <PuzzleDesk puzzle={match.puzzle} snap={snap} press={pressed} log={() => open('log')} disabled={pendingRequest(!!waiting || busy || (!!opponentMove && !snap.botError))} />
  )
  const resolution = cascade && <IceCascade key={cascade.seq} cascade={cascade} sweep={sweep}
    read={face => readSource(controls.board, face)}
    runContinues={!!v.run?.preventedStop && !!v.run.traversal && v.run.phase !== 'run-end' && !v.winner}
    alsoFired={v.cascades?.filter(c => c !== cascade && c.standalone && c.complete)}
    hideHeading={damageHeading}
    inspect={cascadeFocus ? () => open('detail') : undefined} />
  const hasLog = chat.layout !== 'compact' && !review?.playback && !puzzle && (!scripted || review)
  const showLog = hasLog && !pace && (keepLog || (!focus && !funding))
  const logMode = dockChat ? 'chat' : !showLog ? 'hidden' : keepLog ? 'solo' : 'inline'
  // Portrait phones share the waiting header. Never displace a decision,
  // connection warning or prepared response to make room for a recap.
  const turnPreview = chat.portrait && opponentMove && !waiting && !snap.botError && !snap.rewind &&
    match.opponentOnline !== false && !nextAction && !keyboard.preparing && !v.prepared && !discardOnly &&
    v.movementChoice?.state !== 'queued' && v.earlyChoice?.state !== 'queued' && !v.incomingDamage && !v.accessing
  const recap = useLogRecap(desk, review || snap.spectator || scripted || v.winner ? undefined : changes.incoming,
    changes.liveStep, controls.board.timeline, controls.logOpen || !!v.winner || !!pace, logMode, chat.portrait && !turnPreview)
  const update = recap.lines?.length ? { lines: recap.lines, open: openLog, dismiss: recap.dismiss } : undefined
  const compactLog = !review && (
    <button className="bare compactLog" data-unread={recap.unread || undefined}
      data-count={chat.portrait && !update && recap.count || undefined} aria-haspopup="dialog" aria-label={t('Match log')}
      title={t('Match log')} aria-keyshortcuts={keyboard.binding('log')} onClick={() => open('log')}>
      <Icon name="log" />
    </button>
  )
  if (puzzle && v.winner) return <aside className="desk" inert={covered}>{puzzle}{match.editor?.finished}</aside>
  const focusLink = () => focus && print && (
    <button className="bare focusCard" aria-haspopup="dialog" data-preview={faceArt(print)} data-seen={seenStatus(focus, language)}
      data-limit-note={abilityLimitNote(focus, t)} onClick={() => open('detail')}>
      {faceArt(print) && <img key={print.id} src={faceArt(print)} alt="" />}
      <CopyBadge copy={headingCopy} />
      <div>
        {inspectingSeat && <span className="focusPlayer">
          {inspectingSeat.name !== inspectingSeat.role && inspectingSeat.role + ' · '}
          <bdi>{inspectingSeat.name}</bdi>{inspectingSeat.presence && ' · ' + t(catalogKey(inspectingSeat.presence))}
        </span>}
        <h3>{cardLabel(title(print))}{headingCopy && <span className="srOnly"> #{headingCopy}</span>}</h3>
        <small>{t('View full card')} <Glyph name="launch" /></small>
      </div>
    </button>
  )
  const solver = match.puzzle?.position.side ?? (b.puzzle ? b.side : undefined)
  const log = <RecentLog key={controls.board.timeline} hidden={logMode === 'hidden'} solver={solver} unread={recap.unread} timed={controls.options.timeMode === 'both'} detailed={controls.options.detailedLog} log={changes.log}
    liveStep={review ? undefined : changes.liveStep} view={v} heist={b.heist} open={openLog} />
  const decisionSlot = (
    <div className="decisionSlot">
      <div
        className={opponentMove ? 'task opponentTask ' + v.decision : 'task'}
        data-basic-turn={basicTurn && ((!trace && !funding) || opponentMove) || undefined}
        data-action-row={offers ? v.run ? 'run' : 'turn' : undefined}
        data-accessing={access || undefined}
        data-movement-choice={movement && movement.state || undefined}
        data-early-choice={early && early.state || undefined}
        data-card-options={layout}
        data-ice={encountered?.uid}
        data-unrezzed={encountered && !encountered.rezzed || undefined}
        tabIndex={-1}
        role="region"
        hidden={discardOnly || (!!review && !showStage && !focus && !resolution && !trace)}
        aria-label={t('Decision panel')}
        key={opponentMove ? pace ? 'move' + snap.opponentMoveFrom : 'opponent'
          : chosen?.uid || (instruction ? 'lesson' + instruction.number : v.phase)}
      >
        {planning && <PlanningHeader board={controls.board} keyboard={keyboard} />}
        {((!trace && !funding) || opponentMove) && <div className="row">
          {opponentMove ? (
            <OpponentStatus
              view={v}
              phase={phase}
              portrait={chat.portrait}
              recap={turnPreview && update ? { ...update, quiet: recap.quiet } : undefined}
              watching={!!snap.lessonWatch}
              stepping={!!pace}
              name={snap.spectator?.[v.decision] ?? (b.opponent && matchOpponent(b, t, match.chapter))}
              offline={match.opponentOnline === false}
              paused={waiting ? 'Reconnecting' : snap.rewind ? 'Rewind requested' : snap.botError ? 'Opponent needs a retry' : undefined}
            />
          ) : protect ? <PendingBreak board={controls.board} menu={protect} /> : prevention ? (damageIce
            ? <ChoiceSource face={damageIce} onBoard suffix={" · " + t("Resolving")} inspect={() => readSource(controls.board, damageIce)} />
            : !incoming && <small className="damageQuestion">{translate(damage(prevention.hit.amount, prevention.hit.type))} · <span>{v.runner.hand.length} {t('in grip')}</span></small>)
          : inlineHeader ? (
            <div className="inlineIce">
              <ChoiceSource face={inlineHeader} onBoard inspect={() => readSource(controls.board, inlineHeader)} />
              <small><IceStats ice={inlineHeader} /></small>
            </div>
          ) : cardHeading ? focusLink() : signature ? (
            <IdentitySignature key={signature.uid} face={signature} inspect={() => open('signature')} />
          ) : compactSource ? (
            <ChoiceSource key={focus.uid} face={focus} copy={headingCopy} onBoard reacting={!!v.reaction?.source}
              suffix={repeated?.suffix} icon={decidingEarly ? 'launch' : 'info'}
              inspect={() => open('detail')} />
          ) : basicTurn && !instruction && !waiting && !snap.independent && b.runId !== 'lessons' ? (
            <>
              <small className="turnCaption">{t('Your turn')}</small>
              <TurnJump row={controls.board.siteRow} canRun={v.side === 'runner' && menu.targets.size > 0}
                hasHand={our.hand.length > 0} onTip={controls.board.onJumpTip} />
            </>
          ) : (
            <small>
              {b.room && waiting ? t('Reconnecting…') : instruction
                ? <>
                  <span className="lessonStep">
                    {!snap.openHands && !lessonSource && t(catalogKey(capitalize(v.side))) + ' · '}{t('Step')}{' '}
                  </span>
                  {instruction.number} / {instruction.total}
                </>
                : chosen
                ? reviewAtIce ? t(v.run?.phase === 'encounter-ice' ? 'Encounter' : 'Approach') + ' · ' + cardLabel(title(encountered))
                  : choosingSite && !menu.primary.length ? t('Install') : t('Card')
                : psi && onMove
                ? t('Bid in secret')
                : v.winner
                ? t('Final board')
                : review
                ? t('Replay')
                : access
                ? translate(accessLabel(reveal))
                : moving
                ? <Readout className="movementHeading" label="Before jack out" aria-label={movementHeading} help={movementHelp}>
                    {movementHeading}
                    <Glyph name="info" />
                  </Readout>
                : priority
                ? <Readout className="lessonTerm" aria-label={t(catalogKey(opportunity?.heading || 'Your chance to act'))}
                    localizedLabel label={v.window ? t('Priority · Rule {0}', { 0: display(step(v.window, v.active)) }) : t('Priority')} help={<>{passDescription}</>}>
                    {t(catalogKey(opportunity?.heading || 'Your chance to act'))}
                  </Readout>
                : ordering
                ? t(catalogKey(orderHeading(pending)))
                : effects
                ? <EffectStep progress={effects} optional={list.some(a => a.mode === 'done')} />
                : snap.independent || b.runId === 'lessons'
                ? t('Your choice') + (!v.mission ? ' · ' + translate(msg('Play to {0}', our.goal)) : '')
                : v.phase === 'action'
                ? t('Your turn')
                : t('Your decision')}
            </small>
          )}
          {decidingEarly && focus && <Readout className="movementHeading" label="Your chance to act" help={earlyChoiceHelp}>
            <Glyph name="info" />
          </Readout>}
          {access && !instruction && <AccessTicks access={reveal} />}
          {instruction && !chosen && snap.openHands && <OpenHand controls={controls.board} compact />}
          {lessonSource && (
            <button className="bare lessonSource" data-read={t('Read')} aria-label={t('View full card') + ' · ' + title(focus)}
              data-preview={faceArt(focus)} data-limit-note={abilityLimitNote(focus, t)} onClick={() => open('detail')}>
              <span>{snap.openHands && !chosen ? t('Read') : identityName(title(focus))}</span><Glyph name="launch" />
            </button>
          )}
          {basicTurn && <ClickReadout side={v.side} clicks={v[v.side].clicks} setup={controls.board.editor?.setup} dock />}
          {opponentMove && responses && (
            <button className="respondNow" {...keyboard.button('respond')} data-action="respond" title={respondHint} aria-description={respondHint}
              disabled={disabled} onClick={() => pressed('respond')}>{t('Respond')}</button>
          )}
          {opponentMove && nextAction && <PendingAction board={controls.board} keyboard={keyboard} />}
          {opponentMove && !nextAction && command && !snap.spectator && !snap.rewind && v.prepare &&
            <PrepareResponse controls={controls.board} key={controls.board.decisionId} view={v} offer={v.prepare} keyboard={keyboard} disabled={disabled} choose={pressed} />}
          {instruction?.practice && !chosen && (
            <button className="bare hintTool" aria-pressed={practiceHint} title={t(practiceHint ? 'Hide hint' : 'Hint')}
              onClick={toggleHint} disabled={disabled}>
              <Glyph name="hint" /> {t('Hint')}
            </button>
          )}
          {compactLog}
          {chosen && (
            <button className="bare" onClick={back} data-guide={guide?.back}>
              {t(guide?.back ? 'Back to lesson' : 'Back')}
            </button>
          )}
        </div>}
        {(early || movement) && <ChoiceNotice view={v} deciding={moving || decidingEarly} />}
        {effects && needsEffectStep(effects, prompt) && (signature || (compactSource && effects.limit !== 1)) &&
          <small><EffectStep progress={effects} optional={list.some(a => a.mode === 'done')} /></small>}
        {opponentMove && pace && snap.opponentMoveFrom !== undefined &&
          <OpponentPlay after={snap.opponentMoveFrom} log={changes.log} view={v} heist={b.heist} />}
        {opponentMove && snap.lessonWatch && !waiting && !snap.rewind && !snap.botError &&
          <p key={snap.lessonWatch} className="lessonWatch lessonText" role="status">{prose(snap.lessonWatch)}</p>}
        {result && !chosen && <PsiResult key={eventRef(v, result) ?? result.at} event={result}
          nextChoice={!psi && v.phase === 'choice' && focus?.uid === result.uid && !!prompt} />}
        {waitingIce && <div className="inlineIce">
          <ChoiceSource face={waitingIce} onBoard suffix={damageIce && ' · ' + t('Resolving')} inspect={() => readSource(controls.board, waitingIce)} />
          <small><IceStats ice={waitingIce} /></small>
        </div>}
        {incoming && !(prevention && damageIce) && <IncomingDamage threat={incoming} grip={v.runner.hand.length}
          references={references} hideSource={!!waitingIce} />}
        {!opponentMove && !chosen && !instruction && !incoming && !psi && !trace &&
          <ReactionPath view={v} named={signature?.id ?? focus?.id} counted={!!repeated} />}
        {onMove && !chosen && !review && !instruction && <QueuedOrder board={controls.board} />}
        {psi && <PsiPanel bid={psi} sealed={v.decision === 'runner'} />}
        {focus && !preventing && !inlineHeader && !identityFocus && !compactSource && !lessonSource && !funding && !trace && !psi && !(reading && reading.card === focus.id) && (
          <>
            {access ? (
              <AccessCard key={reveal?.ref ?? focus.uid} face={focus} access={reveal} inspect={() => open('detail')} />
            ) : !cascadeFocus && !cardHeading && focusLink()}
            {chosen && <TokenSummary face={focus} stats={cardStats(focus, {
              inspected: { stores: only?.card === focus.uid ? only.terms?.stores : undefined }, strength: true, language,
            })} />}
            {chosen && <AbilityLimitDetails face={focus} />}
            {chosen && chosen.hostedState && <small>{hostedStatus(chosen, t)} · {zoneLabel(cardLocations(v).get(chosen.uid), language)}</small>}
            {chosen && !!focus.hosted?.length && <HostButton face={focus} controls={controls.board} inline />}
          </>
        )}
        {funding ? (
          <FundingPanel key={controls.board.decisionId} payment={funding} board={controls.board} actions={controls.board.actions} log={!opponentMove && compactLog} />
        ) : trace ? (
          <TracePanel key={controls.board.decisionId} board={controls.board} bid={trace} log={!opponentMove && compactLog}
            sub={sub >= 0 ? sub + 1 : undefined} actions={controls.board.actions} />
        ) : <div aria-live="polite">
          {showStage && !amountPrompt && !inlineHeader && !waitingIce && !preventing && !moving && !psi && layout !== 'priority' && (!chosen || (instruction ? !guide?.back : prompt && list.some(isCardPick))) && (!repeatTitle || instruction || layout === 'effects') && (
            <h3 key={JSON.stringify(['heading', locale, instruction?.title, stagePrompt])}
              className={picks?.items[0]?.a.earlyAnswer ? 'targetPrompt' : undefined}>
              {(instruction?.topic === 'tags' || instruction?.topic === 'badPub' || instruction?.topic === 'memory') &&
                <span className="lessonBadge"><Icon name={instruction.topic} /></span>}
              {v.winner
                ? <span>{t(v.winner === 'draw' ? 'Game drawn' : v.winner === 'corp' ? 'Corp wins' : 'Runner wins') + ' · ' + t(catalogKey(v.reason || 'Finished'))}</span>
                : instruction
                ? <span>{prose(instruction.title)}</span>
                : ordering
                ? queue
                  ? <span key="queue" className="triggerCount">{t('Resolve next')} <small key={pending.length}>{pending.length} {t('pending')}</small></span>
                  : <span>{t('Choose what resolves next')}</span>
                : stagePrompt
                ? <LessonContent references={references} source={stagePrompt.source} namesOnly={stagePrompt.namesOnly}>
                    {language.parts(stagePrompt.message)}
                  </LessonContent>
                : genericEffect
                ? <span>{t(amounts ? 'Choose a number' : 'Choose one effect')}</span>
                : pair ? <span>{translate(pair.condition)}</span>
                : onMove && !review
                ? <span>{our.clicks ? clicksLeft : t('Finish your turn')}</span>
                : <span>{translate(stage)}</span>}
            </h3>
          )}
          {opening && <p className="boardCue">{prose(opening.opening)}</p>}
          {instruction && !guide?.back && (
            <LessonReading lesson={reading} references={references}>{instruction.text}</LessonReading>
          )}
          {chosen?.id && guide?.back && instruction?.feedback?.[chosen.id] && (
            <LessonReading references={references}>{instruction.feedback[chosen.id]}</LessonReading>
          )}
          {instruction?.topic === 'facedown' && !guide?.back && (
            <div className="lessonFacedown" aria-hidden="true">
              <Sleeve back={snap.cardBacks?.corp} /><Sleeve back={snap.cardBacks?.corp} />
            </div>
          )}
          {guide?.hint && (controls.board.discard
            ? <div className="guideHint">{translate(guide.hint)}</div>
            : <button className="guideHint bare" disabled={disabled} onClick={event => {
                // Use the actual board control, including any review or target selection.
                event.currentTarget.closest('.table')?.querySelector<HTMLButtonElement>('button[data-guide]')?.click()
              }}>
                <Glyph name="arrow" /> <span>{translate(guide.hint)}</span>
              </button>
          )}
          {pickHint && !duplicateHint && <div className="pickHint" key={JSON.stringify(['pick', locale, pickHint])}>
            <LessonContent references={references} source={english(pickHint)}>{language.parts(pickHint)}</LessonContent>
          </div>}
          {!chosen && !inlineHeader && !waitingIce && !preventing && encountered?.id && (
            <small className="iceStats">{focus && focus.uid !== encountered.uid && <b>{cardLabel(title(encountered))} · </b>}<IceStats ice={encountered} /></small>
          )}
          {!encounterList && !protect && !chosen && !firingRows && !(cascade && !cascade.complete && cascade.ice.uid === encountered?.uid) && encountered?.subs?.map((sub, i) => <SubStatus key={sub.rowId ?? i} sub={sub} index={i} />)}
        </div>}
        {firingRows && <FiringChoices board={controls.board} rows={firingRows} keyboard={keyboard} />}
        {exceptions ? <BreakExceptions key={controls.board.decisionId} board={controls.board}
          keyboard={keyboard} ice={picker} source={chosen} actions={commands} />
          : encounterList && <Subroutines controls={controls.board} keyboard={keyboard} ice={encounterList} manual={manual}
          statusOnly={!picker} blocked={blocked} full={fullBreaks} other={runAbilities} disabled={disabled} />}
        {!encounterList && !!(fullBreaks.length || runAbilities.length) && <BreakOffers live={liveSubs} other={runAbilities} controls={controls.board} actions={fullBreaks} keyboard={keyboard} heading={chosen} disabled={disabled} />}
        {(!chosen || v.side === 'corp' || controls.board.editInstall) &&
          <InstallPreference board={controls.board} actions={chosen ? menu.primary : controls.board.actions} />}
        {source && windowAction && (
          <button className="windowPlay" disabled={disabled} data-preview={faceArt(source)} {...preview.link(undefined, source.uid)}
            data-card-name={printedTitle(source)} onClick={() => select(source)}
            aria-label={t('Review') + ' ' + title(source) + ' · ' + text(language.label(windowAction))}>
            <span>{cardLabel(title(source))} <Glyph name="launch" /></span>
            <span>{richText(language.label(windowAction))}</span>
          </button>
        )}
        {windowTools && windowTools.length > 0 && (
          <div className="windowTools" role="group" aria-label={t('Review available abilities')}>
            {windowTools.map(tool => (
              <button key={tool.uid} disabled={disabled} data-preview={faceArt(tool)} {...preview.link(undefined, tool.uid)}
                data-card-name={printedTitle(tool)} onClick={() => select(tool)}>
                {cardLabel(title(tool))} <Glyph name="launch" />
              </button>
            ))}
          </div>
        )}
        {hasCue && !offer && !rez && !source && !fullBreaks.length && !runAbilities.length && !blocked.length && !windowTools && !v.pickProgress && !picker && !guide && !advice && !(tip && attention?.kind === 'rez') && (
          <>
            {pointer && !hostPrompt && !picks?.automatic && <p className="boardCue" role="status"
              key={JSON.stringify(['pointer', locale, pointer])}>
              <LessonContent references={references} source={english(pointer)}>{language.parts(pointer)}</LessonContent>
            </p>}
            {!!pileCues.length && <DiscardShortcuts sides={pileCues} controls={controls.board} />}
          </>
        )}
        {snap.botError && (
          <p>
            {t(catalogKey(snap.botError))} <button onClick={retry}>{t('Retry')}</button>
          </p>
        )}
        {!picker && !access && coach}
        {advice && (
          <div className="hint" key={JSON.stringify(['hint', locale, advice.action.key, advice.reasonMessage ?? advice.reason])}>
            <b><LessonContent references={references} namesOnly>{language.parts(decisionMessage(v, advice.action))}</LessonContent></b>{' '}
            {advice.reasonMessage
              ? <LessonContent references={references} source={advice.reason}>{language.parts(advice.reasonMessage)}</LessonContent>
              : prose(advice.reason)}
          </div>
        )}
        {((basicTurn && !instruction) || damageHeading) && resolution}
        {protect && <BreakPreventionChoices board={controls.board} menu={protect} source={focus} copy={locations?.get(focus.uid)?.copy} />}
        {prevention && <DamageChoices board={controls.board} menu={prevention} source={focus} copy={locations?.get(focus.uid)?.copy}
          oddEnds={!!firing?.subEffect?.endOnOddCost} />}
        {sharedFace && !heading && <ChoiceSource face={sharedFace} copy={locations?.get(sharedFace.uid)?.copy}
          onBoard inspect={() => readSource(controls.board, sharedFace)} />}
        <fieldset className="commands" disabled={commandsDisabled}
          data-moving={moving || undefined}
          data-skip-break={!!skipBreak || undefined}
          data-offer={offer && list.length === 1 && (list[0].mode === 'decline' || isDeclineRestMode(list[0].mode)) || undefined}
          data-prevention={!!incoming && list.every(a => a.pickPurpose === 'preventDamage') || undefined}
          data-secret={!!psi || undefined}
          data-effects={!!effects || undefined}
          data-order={ordering || undefined}
          data-repeat={!!repeated && !offer || undefined}
          data-confirmation={!!sharedFace && !repeated && simpleConfirmation(commandsShown) || undefined}
          data-pair={!ordering && !effects && list.length === 2 && list.every(a => a.kind === 'choice' && !origins.has(a)) || undefined}>
          {retryEncounter && <button onClick={() => pressed('undo')}>
            <Glyph name="undo" /> {t('Retry this encounter')}
          </button>}
          {!chosen && draft?.programs && <ProgramBill view={v} draft={draft} />}
          {!chosen && draft && !picks?.offBoard && (draft.programs || draft.keys.length > 0 || !picks?.alternatives.length) &&
            <button className="primary" data-commit-picks disabled={visibleLimit(!draft.canCommit, 'selection')}
              {...keyboard.button(draft.canCommit ? 'end' : undefined)}
              onClick={() => controls.board.commitPicks(draft.keys)}>{richText(translate(draft.labelMessage))}</button>}
          {offer ? <ChoiceOffer board={controls.board} picks={picks} show={() => showPicks(true)} /> : !chosen && picks && (
            <button className="pickOpener" aria-haspopup="dialog" onClick={() => showPicks(true)}>
              {t(v.pickProgress?.orderedPrints ? 'Arrange R&D' :
                draft?.keys.length ? 'Review selection' :
                picks.automatic ? (v.pickGroup || draft?.programs ? 'Choose cards' : 'Choose a card') : 'View eligible cards')} · {draft?.keys.length || picks.items.length}
              <Glyph name="launch" />
            </button>
          )}
          {queue ? <>
            <TriggerQueue board={controls.board} actions={shown.filter(a => a.trigger)} counts={counts} face={actionFace} label={a => labels(a).label} />
            {list.filter(a => !a.trigger).map(a => btn(a))}
          </> : access ? <AccessCommands v={v} actions={shown} blocked={notes?.blocked} button={btn} /> :
          pair ? <UpfrontEffects key={controls.board.decisionId} pair={pair} hint={advice?.action ?? taught}
            button={(a, first) => btn(a, undefined, first)} /> :
          split ? <EffectSplit key={controls.board.decisionId} menu={split} board={controls.board} /> :
          amounts ? <AmountChoices key={controls.board.decisionId} menu={amounts}
            button={(a, label, main) => btn(a, undefined, undefined, label && translate(label), main)} /> :
          !funding && !preventing && !exceptions && abilityGroups(rows.map((a, i) =>
            'reason' in a ? (!a.kind || ['break', 'pump', 'expend'].includes(a.kind)
              ? <AbilityButton key={unavailableKey(chosen!, a, i)} controls={controls.board} face={chosen!} blocked={a}
                  shared={heading?.uid === chosen!.uid} copy={headingCopy}
                  terms={a.terms} />
              : <UnavailableButton key={unavailableKey(chosen!, a, i)} action={a} />) :
            'taken' in a ? <ResolvedEffect key={a.mode} row={a} /> :
            panelOffers.includes(a) ? null : a.kind === 'select' && !a.trigger && a.id && !chosen ? (
              <div className="candidate" key={a.key}>
                {btn(a)}
                <button
                  title={t('Inspect') + ' ' + title(actionFace(a))}
                  aria-label={t('Inspect') + ' ' + title(actionFace(a))}
                  onClick={() => select(actionFace(a))}
                >
                  <Glyph name="info" />
                </button>
              </div>
            ) : (
              btn(a)
            ),
          ), !!effects || !!ordering)}
          {chosen && shown.map(a => <InstallReviewButton key={a.key} board={controls.board} action={a} />)}
          {rez && menu.cards.has(rez) && btn(rez)}
          {approach && (
            <PanelCommand shortcut="approach" {...keyboard.button(rez ? 'rezPass' : 'approachPass')}
              localizedLabel label={text(approachLabel)} aria-haspopup={false}
              aria-describedby={passDestination ? passDestinationId : undefined}
              help={rez ? 'Rez this ice and pass priority once before the encounter. A new play or reveal restores your usual pauses.' :
                destination?.server ? <>{translate(msg('Pass priority once as you approach {0}. A new play or reveal restores your usual pauses.', destination.server))}</> :
                'Pass once at the next ice. If the Corp just passes between ice, your pass still counts. A rez or other play restores your usual pauses.'}
              open={() => pressed(approach.key, false, { passOnApproach: true })}>
              <span><Glyph name="fastForward" /> {richText(approachLabel)}</span>
              {passDestination && <span className="passDestination" id={passDestinationId}>{translate(passDestination)}</span>}
            </PanelCommand>
          )}
          {shortcut}
          {!guide && (!selecting || !!fullBreaks.length) && !!menu.extra.length && (
            <button {...keyboard.button('more')} aria-expanded={more} onClick={() => setMore(!more)}>
              {t(more ? 'Fewer options' : 'More options')}
            </button>
          )}
        </fieldset>
        {chosen && separate && <UnavailableDetails face={chosen} />}
        {!chosen && v.priorAccess && <AccessReceipt result={v.priorAccess} />}
        {v.pickSteps && !chosen && <PickSteps steps={v.pickSteps} />}
        {v.pickProgress && !chosen && <PickProgress view={v} draft={draft} disabled={disabled} />}
        {chosen && ambushAsset(chosen.id) && list.some(a => a.kind === 'rez') && (
          <p className="cue">{prose('This ambush works while facedown. Rezzing reveals it to the Runner.')}</p>
        )}
        {!basicTurn && !damageHeading && (trace && resolution
          ? <details className="traceSubs"><summary>{t('Subroutines')}</summary>{resolution}</details>
          : resolution)}
        {(picker || access) && coach}
        {chosen && print && showPrint &&
          !advice && (!guide || guide.back) && (!print.id || spec(print)?.text) && (
          <div className="rulesText printedRules">
            {print.id ? <PrintedRules id={print.id} face={print.face} rules={spec(print)!.text} /> : t('Facedown')}
          </div>
        )}
      </div>
    </div>
  )
  return (
    <aside ref={desk} className="desk" inert={covered}
      data-turn-panel={turn && !scripted && !puzzle && !progressDock || undefined}
      data-opponent-bar={opponentMove && !pace && !puzzle && !snap.spectator && !v.run && !v.prepare && !nextAction && !discardOnly || undefined}
      data-log-mode={review?.playback ? 'replay' : logMode === 'hidden' ? undefined : logMode}
      data-break-picker={!!encounterList || undefined}>
      {!chat.portrait && update && <LogRecap {...update} />}
      {puzzle}
      {(dockChat || hasLog) && (
        <div className={dockChat ? 'deskFeeds' : keepLog && !pace ? 'soloLog' : 'inlineLog'}>
          {log}
          {dockChat && <div className="chatDock" ref={chat.attach} />}
        </div>
      )}
      {decisionSlot}
      {progressDock && <fieldset className="commands progressDock" data-run={!!v.run || undefined}
        aria-label={pace ? t('Opponent moves') : undefined}
        disabled={advance ? commandsDisabled : disabled || pendingRequest(pace?.busy)}>
        {pace ? <>
          <PanelCommand tone="primary" data-opponent-pace="next" onClick={() => pace.next()}>{t('Next move')}</PanelCommand>
          <PanelCommand data-opponent-pace="auto" onClick={() => pace.set(false)}>{t('Auto')}</PanelCommand>
        </> : advance ? btn(advance) : <UnavailableProgress forced={v.run?.traversal === null}
          why={chosen ? 'card' : !onMove ? 'waiting' : priority?.fires && !prompt ? 'fire' : 'choice'} />}
      </fieldset>}
      {balances && <BasicActions board={controls.board} keyboard={keyboard} offers={balances} labels={labels} priority={progressDock} />}
      {discardOnly && coaching && <div className="task" role="status">{coaching}</div>}
      {review && <>
        {review.playback && <RecentLog solver={solver} timed={controls.options.timeMode === 'both'} detailed={controls.options.detailedLog} log={changes.log} view={v} heist={b.heist} replay={review.playback} open={openLog} />}
        {snap.rewind && <TableTalk snap={snap} offline={waiting} />}
        <ReviewControls b={b} online={!waiting} review={review} log={() => open('log')} references={references} />
      </>}
      <div className={snap.spectator ? 'tools' : 'tools playerTools'} hidden={!!review}>
        {match.viewingControls?.(chat.dock)}
        {snap.perspective === 'omni' && <OpenHand controls={controls.board} compact />}
        {discardOnly &&
          <button className="bare compactLog" aria-label={t('Match log')} onClick={() => open('log')}><Icon name="log" /></button>}
        {command && !v.winner && (
          <>
            {!match.editor && <TableTalk snap={snap} dock={chat.dock} offline={waiting} opponentOnline={match.opponentOnline}
              undo={snap.undo && !puzzle ? { busy, perform: () => pressed('undo') } : undefined} />}
            {scripted && (
              <button disabled={pendingRequest(!!waiting || busy)} onClick={() => open('free')}>
                {t('Free play')}
              </button>
            )}
            {!scripted && !match.editor?.actionsOnly && (
              <>
                <div className="toolPair pauseTools" role="group" aria-label={t('Pauses')}>
                  <Readout {...keyboard.button('hold')} disabled={disabled} aria-pressed={!!v.holding}
                    label="Pause next" help={holdHint} open={() => pressed('hold')}>
                    <Glyph name={v.holding ? 'check' : 'pause'} />
                    <span>{t('Pause')}{locale === 'en' && <span className="nextLabel"> {t('next')}</span>}</span>
                  </Readout>
                  {v.stops && (
                    <Readout {...keyboard.button('timing')} className="toolArrow" disabled={disabled} label="Timing"
                      open={() => open('timing')} help={t('Choose when play pauses for abilities.') +
                        (keyboard.binding('timing') ? ' (' + keyboard.keys.timing + ')' : '')}>
                      {match.editor && <span>{t('Timing')}</span>}
                      <Glyph name="chevron" />
                    </Readout>
                  )}
                </div>
                {onMove && !controls.board.discard && !b.room && !puzzle && (
                  <button className="hintTool" onClick={advice || hintStatus === 'loading' ? cancel : requestHint}
                    aria-pressed={!!advice} aria-busy={hintStatus === 'loading'} aria-label={hintLabel} title={hintLabel}>
                    <Glyph name={hintStatus === 'loading' ? 'resolving' : hintStatus === 'failed' ? 'retry' : 'hint'} /><span>{t('Hint')}</span>
                  </button>
                )}
              </>
            )}
          </>
        )}
        {keyboard.live && <ShortcutGuide keyboard={keyboard} breakers={breaks.sources.length} edit={() => open('shortcuts')} />}
        {match.navigation && (
          <button className="playMenu" aria-label={t('Menu')} aria-haspopup="dialog" title={match.warning && t(catalogKey(match.warning))}
            aria-description={match.warning && t(catalogKey(match.warning))}
            onClick={e => { e.currentTarget.focus({ preventScroll: true }); open('menu') }}>
            <span>{t('Menu')}</span><ViewerCount snap={snap} offline={waiting} />
          </button>
        )}
        {!snap.spectator && !match.editor && !review && !covered && <MatchButton open={() => open('match')} />}
        {!!turnPasses?.length && <KeptPasses board={controls.board} />}
      </div>
    </aside>
  )
}
