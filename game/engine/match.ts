import type { InstallLocation } from './installLocation.ts'
import { ruleIndex } from './ruleIndex.ts'
import { currentCardPool, lastUnversionedPool, soloCardFormat } from './cardPool.ts'
import { firstBreakerIncrease } from './breakRequirements.ts'
import { cardSubtype, cardStrength } from './cardStats.ts'
import { ruleOrigin, originAction, projectOrigin, type ActionOrigin, type LogOrigin, type PrivateCard } from './logOrigin.ts'
import { advancementAdjustment, scoreCandidate, scoreReason } from './agenda.ts'
import { pointTotal, pointValue, winGoal } from './playerStats.ts'
import { explainCardActions } from './unavailable.ts'
import { catalogKey, cardName, english, joinMessages, labeled, msg, serverName, serverSlot, type Message } from './messages.ts'
import * as L from './logMessages.ts'
import { collectPrice, quotePrice, recordPrice, type Price, type PricePart } from './priceDetails.ts'
/** Native generators run one obligation at a time. The named stages
 * registered below carry the game forward across decision boundaries. */
import { createHash, createHmac } from 'node:crypto'
import { stableJSON } from '../stableJSON.ts'
import { rigCopies } from '../decisionLabels.ts'
import { winLabels, winMessage, type WinCondition } from '../outcomes.ts'
import { activePrint, cards, deckCopies, type CardTitle, type Deck } from '../catalog.ts'
import { Piece, registry, amounts, promptFields, hintFields, duringRun, choiceValue, sourcePiece, type ChoiceContext, type PriorityIntent, type RuleChoice, type TrashActor } from './api.ts'
import type { Puzzle } from '../puzzles/types.ts'
import { Objective, placePuzzle } from './puzzle.ts'
import { openingFlags } from '../puzzles/turnHistory.ts'
import { Mission, prepare } from './mission.ts'
import type { Heist } from '../heist/model.ts'
import { auditBadPub, HeistRules } from '../heist/rules.ts'
import { selectSetup } from '../story/setup.ts'
import { alwaysReviewPrograms, changesPriority, currentTimingVersion, isPreferenceKey, parseStop, precedesIce, priorityPhase, timingMode, toggleFunding, type InitialTiming, type Policies, type Stop } from './timing.ts'
import { decoratePick, InvalidPick, pickByTitle, planPicks } from './groupPick.ts'
import { InvalidDiscard, validateDiscards } from './turnDiscard.ts'
import type { BoardDetail, EffectType, Action, CardAction, PublicOutcome, CardAccess, CascadeRow, DamageFormula, DamageType, MovePlan, PlayEvent, Side, Winner, View, Frame, MissionId, MissionSetup } from '../types.ts'
import type {
  Game,
  PendingTiming,
  FundingOptions,
  ModifierObserver,
  PickDetails,
  Question,
  MoveContext,
  RevealOptions,
  LookOptions,
  ShuffleBatch,
  PlayerState,
  Site,
  Run,
  BreakTargets,
  Flow,
  Decision,
  Definition,
  Option,
  Subroutine,
} from './api.ts'
import {
  type Ability, type Offer, type Position, abilityFlow, mechanic, answerQuestion, ask,
  domainQuestion, publish, isolatedPhase, isolatedSeat, offer, positionAt, reply, reprojectDecision,
} from './effects.ts'
import {
  actionKind, repeatRestriction, addExpiringPumps, basics, cardAbilities, clickWindow, priorityCardWindow, responseWindow,
  windowAbilities, checkActivation,
  paidOrigin, priorityOrigin, type PriorityOrigin, type PaidOrigin,
} from './actions.ts'
import { approachPass } from './approachPass.ts'
import { afterDecision, prepareResponse, quoteWindow, type Prepared } from './preparedResponse.ts'
import { coversTurnPass, turnPassQuote, type TurnPasses } from './turnPass.ts'
import { finishRun, makeRun, movementOptions, reportRunStop, runCosts, runOrigin } from './run.ts'
import { encounterIce, fireSub, breakSubs, printedLeft, breakLimit, paidSubOffer, planPaidSub } from './encounter.ts'
import { Transcript, type GainReceipt, type EventRef, type TrashReceipt } from './transcript.ts'
import { Resources, basicSource, type AbilityName, type HiddenCost, type ResourceSource } from './resources.ts'
import { Cascades, LiveCascadeRow } from './cascades.ts'
import { Payments, creditSources, gain, gainFrom, modifierCredits, money } from './payments.ts'
import { accessAbility, advanceBreach, breachCards, accessDecision, payTrashGrip, type AccessResult, type BreachStep } from './access.ts'
import { planArchivesDeclines } from './declineRest.ts'
import { bag, offRun, central, centralIds, serverLabel, other, remove, sides, type Occurrence } from './state.ts'
import type { TurnOrders } from './turnOrder.ts'
import {
  clearIntent, deferredChoices, intentView, interruptIntent, openMovement, queueEarlyAnswer, queueMovement, withEarlyQuestion,
  type EarlyQuestion,
} from './earlyChoice.ts'
import { earlyQuestion, observes, reactionAnswers, reactionView, repeatScore, suspendedOrder, resolveReactions, staticCondition, type ReactionWindow, type Resolving } from './reactions.ts'
import { install, installAndRez, planProgramInstall, swapCorpCard } from './install.ts'
import {
  InvalidInstall, type InstallState, canInstall, destinations, installServers, installDestination,
  planServerInstall, quoteInstall, validateProgramReview,
} from './installPlan.ts'
import { enforceMemory, memoryPenalty, programMemory } from './memory.ts'
import { rez, rezFreeGroup, rezShortfallHint } from './rez.ts'
import { extraClickPrice, isEventOrOperation, playAdjustment, playReason } from './playPlan.ts'
import { accessAudience, boardView, decisionView, isVisible, lingeringUpgrades, publicCard, publicAction, runSource, runView, type Viewer } from './projection.ts'
import { interchangeableSources } from './interchangeable.ts'
import { immuneToTrash, accessOrigin, attachInstalled, preventedDamage, def, printed, programLocked, sub, action, isHostedCondition, modifierSources, noteStorage, runnerScoreActive, trashDiscount } from './pieces.ts'
import { EncounterRow, iceSubs, refreshSubs } from './encounterSubs.ts'
import { canPumpToBreak, InvalidBreak, plannedBreak } from './breakers.ts'
import {
  responseKey, recordRunPass, priorityStop, nextIce, privateTiming, passAfterDiscard, discardContext, hiddenRoot,
  paidAbility, samePaidAbility, type PaidAbility, type IceOffer,
  passedInstallBeforeTurn, samePurge, changedBeforeAction, passAtRunnerStart,
} from './priority.ts'
import { beforeVirusCashOut } from './purge.ts'
import { newlyFundedDamage } from './damageThreats.ts'
import { capturePuzzleChoices } from './puzzleChoices.ts'
import { distinguishCombinedModes, queuedChoice, namedDesign, offerKey, pricedChoice, priorityOptions, publicMode, semanticIds, wireTerms } from './choices.ts'
import { choiceView } from './persistentChoices.ts'

// Credentials are supplied only to the live engine and cannot be captured
// in a rule image. Offline simulations keep their deterministic deal seed.
const choiceKeys = new WeakMap<Match, string>()
const noop = function* () {}
const responseControl = (key: string) => key === 'respond' || key.startsWith('respond/')
const control = (key: string) =>
  key === 'cancel-order' || key === 'concede' || responseControl(key) || isPreferenceKey(key)
// A paid option shares the action menu but does not consume an action.
// This partition is local to the freshly built menu, including after restore.
const paidOptions = new WeakSet<Option>()
type ReactionsResolution =
  | Table & { window: ReactionWindow; cause: 'cost' }
  | Table & { window: ReactionWindow; cause: 'collection' }
type UninstallResolution =
  | CardEffect & { removal: 'hosted' }
  | CardEffect & { removal: 'ability' }
  | Table & { removal: 'memory' }
type DrawResolution =
  | Table & { side: Side; drawing: 'both'; n?: number }
  | Table & { side: Side; n: number; drawing: 'individual'; owner?: EventRef }
type AgendaResolution =
  | CardEffect & { ignoreCosts: boolean; claiming: 'beforeScore' }
  | Agenda & { claiming: 'cost' }
  | Agenda & { source?: string; previous: number; claiming: 'score-area' }
  | CardEffect & { claiming: 'unblanked' }
  | CardEffect & { claiming: 'heist' }
type QuotedPlay = Operation & { origin: string; price?: Price }
type PlayResolution =
  | QuotedPlay & { x?: number; playing: 'credits' }
  | QuotedPlay & { playing: 'additional-cost' }
  | QuotedPlay & { playing: 'payment' }
  | Operation & { playing: 'unblanked' }
  | Operation & { playing: 'played' }
  | Operation & { playing: 'ability' }
  | CardEffect & { playing: 'discard' }
  | CardEffect & { playing: 'play' }
type PriorityResolution =
  | { state: PriorityWindow; run?: Run; interrupt: 'payment' }
  | PriorityWindow & { interrupt: 'fullBreak' | 'weakHost' }
  | { state: PriorityWindow; hardware?: true; interrupt: PriorityOrigin }
  | PriorityWindow & { interrupt: 'usedHardware' }
  | PriorityWindow & { interrupt: 'end-run' }
type OpeningResolution =
  | { g: Match; side: Side; setup?: MissionSetup; deal: 'hand' | 'openingStack' }
  | Mulligan & { deal: 'mulligan' }
  | Table & { deal: 'setup' }
type TurnStartResolution =
  | Turn & { timing: 'start-window' }
  | Turn & { timing: 'turnStart' }
  | Table & { timing: 'mandatory-draw' | 'afterMandatoryDraw' }
  | Table & { timing: 'heist' }
type ActionPhaseResolution =
  | Table & { timing: 'payment' }
  | Table & { timing: 'response'; combined: boolean }
  | Table & { timing: 'action' }
  | Table & { timing: PaidOrigin }
  | Table & { timing: 'memory' }
  | Table & { timing: 'heist' }
  | Table & { timing: 'actionEnd' }
type TurnEndResolution =
  | Table & { side: Side; count: number; timing: 'discard' }
  | Turn & { timing: 'end-window' }
  | Turn & { timing: 'turnEnd' }
  | Turn & { timing: 'heist' }
type RunInterruptResolution =
  | Table & { run: Run; event: 'jackOut' }
  | Table & { run: Run; source?: Piece; row?: CascadeRow; action?: CardAction; event: 'wouldEndRun' }
type AccessCardResolution =
  | RevealAccess & { event: 'beforeArchivesAccess' | 'access-cost' }
  | Access & { event: 'free-steal' }
  | Access & { event: 'accessEnd'; result?: AccessResult }
  | Omit<RevealAccess, 'access'> & { event: 'access' }

type Table = { g: Match }
type TrashMode = 'faceup' | 'sabotage' | 'damage' | 'replace' | 'cost'
type RigProtection = Table & {
  direct: Map<Piece, Side | 'game'>
  mode?: TrashMode
  receipt?: TrashReceipt
  p: Piece
  targets: Piece[]
  skipped?: string[]
}
// A click action remains in progress through any number of decisions.
// Its actor is the active player. A basic action implies its own source.
type ActiveAction = { kind: string; target?: Piece; source?: ResourceSource }
const leaveAction = new WeakMap<Match, () => void>()
type CardEffect = Table & { p: Piece }
type Prevention = Table & {
  type: DamageType; pending: Map<Piece, Piece['marks']>; asked: Set<Piece>; side: Side; passes: number
}
type PreventionOffer = Prevention & { offered: Piece[] }
type Damage = Table & {
  type: DamageType; previous: number; formula?: DamageFormula; origin?: Parameters<Transcript['damage']>[3]
}
type AgendaAward = Omit<NonNullable<View['agendaWin']>, 'at' | 'event'> & { entry?: EventRef }
type Agenda = CardEffect & { origin?: ActionOrigin; side: Side; counters: number; lastAdvance: number | null; excess: number }
type Operation = CardEffect & { removeAfter: boolean; waiveAdditional?: true }
type VariableCost = Operation & { origin: string; adjustment: number; parts?: PricePart[] }
export type Access = CardEffect & { step?: BreachStep; source?: string; previous?: AccessContext; protectedRun?: Run }
type RevealAccess = Access & { access: CardAccess; run?: Run; zone: string }
type AccessContext = { piece: Piece; access: CardAccess; audience?: 'runner' }
type MenuAnswer = { decision: Decision; index: number }
type Mulligan = Table & { side: Side; fixed?: number }
type PriorityWindow = Table & {
  window: Stop
  offered?: Piece
  offer?: IceOffer
  requested: boolean
  runnerPassed: boolean
  untouched: boolean
  side: Side
  passes: 0 | 1
}
type Turn = Table & { side: Side }
type ResponseBaseline = {
  grip: number
  tags: number
  credits: number
  scores: number
  revealed: number
  stackChanges: number
  stackSize: number
}
type DiscardPhase = Table & { discards: Piece[] }
type ActionOffer = Table & { priority?: 'response' | 'last' }
type PriorityMenu = {
  state: PriorityWindow
  movement?: true
  trigger?: EarlyQuestion
  approach?: EarlyQuestion // Existing saved approach menus
  displaced?: true
  allPumps?: true
  pause?: { reason: NonNullable<Decision['pause']>['reason']; ability?: PaidAbility }
}
type PriorityPlay = { resolve: Flow; origin: PriorityOrigin; hardware?: true }
const Halt = Symbol('result')
export { InvalidInstall }
// Offline analysis starts at an action window, without a puzzle objective.
// Restore public effects before the engine constructs the first menu.
export type AnalysisPosition = { position: Puzzle; restore: (game: Match) => void }

// Only synchronous reads of the same board can share membership. A hypothetical
// board inheriting from a match (e.g. an approach preview) must read its own zones.
type ProjectionInputs = {
  active: Record<Side | 'both', readonly Piece[]>
  modifiers: readonly Piece[]
  key: (index: number) => string
}
const projecting = new WeakMap<Match, ProjectionInputs>()

export class Match implements Game {
  // The active decision stays private to the match. Rules modules
  // share the live board through Match. Cards receive the narrower Game API.
  private seed: string
  private lists: Record<Side, Record<string, number>>
  private trashSerial = 0
  private randomIndex = 0
  private uidIndex = 0
  private actionIndex = 0
  // New public outcomes for this input, consumed before committing the frame.
  readonly moveOutcomes: PublicOutcome[] = []
  private resultAction?: CardAction
  private resultOrigin?: LogOrigin
  private pointCrossing?: { side: Side; entry: EventRef; action?: CardAction }
  private fatal?: NonNullable<View['flatline']> & { audience?: Side | 'omni' }
  private generation = 0
  // Absent in images written before decision-scoped credentials.
  private wire?: { version: 'h1'; scope: string; branch: number; legacy?: true } = { version: 'h1', scope: 'offline', branch: 0 }
  get legacyChoices() { return !this.wire || !!this.wire.legacy }
  upgradeMenu(scope: string, branch: number, choiceKey?: string) {
    if (!scope || !Number.isSafeInteger(branch) || branch < 0) throw Error('Missing match or branch')
    if (choiceKey) choiceKeys.set(this, choiceKey)
    this.wire = { version: 'h1', scope, branch, ...(this.legacyChoices && { legacy: true }) }
  }
  private effectSide?: Side
  get effectController() { return this.effectSide }
  // Nested plays and costs can change the source without changing the
  // controller. Use the same scope as the log and ledger, also on resume.
  get effectSource() {
    const source = this.resources.current
    return typeof source === 'object' ? source.card : undefined
  }
  get effectAction() { return this.resources.action }
  private firingIce?: Piece
  get firingPrint() {
    const row = this.cascades.current
    if (!(row instanceof LiveCascadeRow)) return
    const sub = row.instruction
    return ruleIndex().subroutines.get(sub instanceof EncounterRow ? sub.instruction : sub)?.ref[0]
  }
  firingEntry(source: Piece) {
    return this.firingIce === source ? this.cascades.firingEntry() : undefined
  }
  spendingBlocker?: Piece
  private transitions = 0
  // One-input receipt for the server. Even an automatically prepared play
  // that returns to the action menu invalidates a pending click.
  private responsePlayed = false
  private disclosure = 0
  // Timing only. Track changes to the stack and public reveals without
  // consulting the identity, order or installability of any hidden card.
  private stackInfo: { changes: number; revealed?: string } = { changes: 0 }
  readonly spectators: boolean
  readonly cardPoolVersion: number = currentCardPool
  readonly publicFormat?: string
  // Offline workers can omit presentation-only explanations and stat
  // deltas. Timing, legal menus, disclosures and transcripts stay intact.
  declare readonly headless?: true
  readonly transcript: Transcript
  readonly manualFunding = { corp: false, runner: false }
  readonly manualWindows = { corp: false, runner: false }
  private policies: Record<Side, Policies> = { corp: {}, runner: {} }
  private holds = { corp: false, runner: false }
  private declinedDuringBreak?: Set<string>
  get hasBreakPlan() { return !!this.declinedDuringBreak }
  private selectedBreak?: () => Flow
  blockedIceSubtypes?: Set<string>
  turnChoices?: Game['turnChoices']
  distinctAction?: Game['distinctAction']
  private responsePass: string | { key: string; context: string; generation?: number } = ''
  private responseBaseline?: ResponseBaseline
  private currentAction?: ActiveAction
  private responseRequest?: { side: Side; choice?: string }
  // Keep the open decision intact. Live play requests the latest timing;
  // puzzle playback requests only the upgrades recorded along the way.
  timingVersion: number = currentTimingVersion
  private pendingTimingUpgrade?: number
  needsTimingUpgrade(version: number = currentTimingVersion) {
    return version > (this.pendingTimingUpgrade ?? this.timingVersion)
  }
  resumeTiming(version: number = currentTimingVersion) {
    if (!this.needsTimingUpgrade(version)) return false
    this.pendingTimingUpgrade = version
    return true
  }
  // Live heads and rewind branches can refresh an uncommitted menu.
  // Earlier timing formats and interruptions still upgrade at a boundary.
  // Playback never calls this and the original archived board stays intact.
  refreshCardOffer() {
    if (this.timingVersion < 10 || this.timingVersion >= currentTimingVersion || this.windowDepth > 1 || this.priorityIntent ||
        this.prepared || this.pendingApproach || this.responseRequest) return false
    const position = this.decisionState()
    const { choice } = position
    if (choice.card || choice.mechanic || (choice.choose !== 'action' && choice.choose !== 'paid-ability')) return false
    if (position.active.some(({ owner }) => !('mechanic' in owner) ||
        !['encounter', 'run', 'action-phase'].includes(owner.mechanic))) return false
    this.timingVersion = currentTimingVersion
    this.current = reprojectDecision(position)
    return true
  }
  private upgradeTimingAt(boundary: 'window' | 'play', committedOffer = false) {
    const version = this.pendingTimingUpgrade
    if (!version) return
    if (boundary === 'play') {
      // The old offer has been answered. Use current timing for the cost
      // and effects, even inside a paid window. Earlier recorded upgrades
      // waited for a new window and must still replay that way.
      if (version < 10) return
      // An old paid activation or install can already carry a signed
      // price or host. Finish it before changing either requirement.
      if (committedOffer && version >= 11 && this.timingVersion < version) {
        this.timingVersion = Math.max(this.timingVersion, 10)
        return
      }
    } else if (this.windowDepth || this.priorityIntent || this.prepared ||
               this.pendingApproach || this.responseRequest) return
    this.timingVersion = version
    this.pendingTimingUpgrade = undefined
  }
  private get combinedMovement() { return this.timingVersion >= 1 }
  get openWindowOptions() { return this.timingVersion >= 2 }
  get turnWindowOptions() { return this.timingVersion >= 3 }
  get publicQuestions() { return this.timingVersion >= 4 }
  get publicPicks() { return this.timingVersion >= 5 }
  priorityIntent?: PriorityIntent
  private pendingApproach?: string
  private prepared?: Prepared
  private turnPasses?: TurnPasses
  private windowDepth = 0
  // Recorded pool 9 positions already include the extra costs. Live
  // upgrades extend those rules without changing the naming pool.
  get quotesBreakFees() { return this.cardPoolVersion >= 9 || this.timingVersion >= 11 }
  get afterOperation() {
    if (this.timingVersion < 11) return this.flags.lastOperation === (this.flags.actions || 0)
    // A combined response/action menu represents the first paid window.
    return this.flags.operationWindow === (this.windowDepth || 1)
  }
  readonly installs: InstallState = { lastRemote: 0, pending: new Set() }
  // An explicit flow drives opening deals and isolated rule sequences.
  // Between live decisions only the pending domain effects remain.
  private program?: Flow
  private current!: Decision
  decisionState() { return positionAt(this.current) }
  // Rule codes are public. An encoded ability key includes the selected
  // copy and must never be copied into an opponent's log.
  get ruleOrigin() {
    if (this.accessing) return 'access'
    if (this.run) return 'run'
    const action = this.currentAction
    if (action) return basicSource(action.kind) ?? (action.kind === 'draw' || action.kind === 'purge' ? action.kind : 'action')
    return this.serial ? 'turn' : 'setup'
  }
  get actionInProgress() { return this.currentAction }
  private reissued?: string
  private accessing?: AccessContext
  private get reveal() { return this.accessing?.piece }
  get privateAccess() { return this.accessing?.audience === 'runner' }
  private mission?: Mission
  private heist?: HeistRules
  get missionState() { return this.mission?.view(this) }
  get missionActive() { return !!this.mission }
  get raid() { return this.heist }
  get heistEffects() { return this.heist?.effects }
  private objective?: Objective
  private accessedRoot?: string
  resolving?: Resolving
  turnOrders?: TurnOrders
  private delayed: Piece[] = []
  private reversible = false
  private agendaWin?: AgendaAward
  private incoming?: { type: DamageType; amount: number; id?: string; audience?: Viewer }
  private failedDraw?: number
  goal: number
  corp: PlayerState
  runner: PlayerState
  active: Side = 'corp'
  turn = 0
  serial = 0
  flags = bag()
  run?: Run
  servers: Site[] = centralIds.map(id => ({
    id,
    label: serverLabel(id),
    ice: [],
    root: [],
  }))
  rig: Piece[] = []
  winner?: Winner
  reason?: string
  winCondition?: WinCondition
  constructor(seed: string, corp: Deck, runner: Deck,
    scenario?: MissionId | { mission?: MissionId; setup?: MissionSetup; heist?: never } | { heist: Heist; setup: MissionSetup },
    puzzle?: (Puzzle & { replay?: true }) | AnalysisPosition, spectators = false, publicFormat?: string, timing?: InitialTiming,
    presentation: 'full' | 'headless' = 'full') {
    this.seed = seed
    this.spectators = spectators
    this.publicFormat = publicFormat ?? soloCardFormat(corp.format, runner.format)
    if (presentation === 'headless') this.headless = true
    this.transcript = new Transcript(this, spectators)
    this.lists = { corp: Object.freeze({ ...corp.cards }), runner: Object.freeze({ ...runner.cards }) }
    this.goal = corp.format === 'starter' && runner.format === 'starter' ? 6 : 7
    const spec = typeof scenario === 'string' ? { mission: scenario } : scenario
    this.corp = this.player(corp, spec?.setup?.corp?.scoredAgenda)
    this.runner = this.player(runner)
    if (puzzle && !('position' in puzzle)) {
      this.objective = new Objective(puzzle)
      timing = puzzle.timing
      // Reconstruct saved choices at their original timing. A new attempt
      // at the same puzzle gets the full menu like any other new game.
      if (puzzle.replay) {
        this.timingVersion = puzzle.solutionVersion ?? 1
        this.cardPoolVersion = puzzle.solutionPool ?? lastUnversionedPool
      }
    }
    if (spec && 'mission' in spec && spec.mission) this.mission = new Mission(spec.mission)
    if (spec?.heist) {
      this.heist = new HeistRules(spec.heist, spec.setup.heistIntel)
      if (spec.heist.job === 'hq' && spec.heist.payload === 'publish') this.corp.badPub = auditBadPub
    }
    const setup = spec?.setup ?? (this.mission && selectSetup(this.mission.id, corp, runner, n => this.random(n)))
    // Some raids enter the first turn directly, without a mulligan decision.
    if (timing) for (const side of sides) {
      const settings = timing[side]
      if (settings) this.applyTiming({ side, settings })
    }
    this.program = this.match(setup, puzzle)
    this.next()
    this.program = undefined
    this.transcript.endStep()
  }
  uid() {
    return createHmac('sha256', this.seed)
      .update('handle' + this.uidIndex++)
      .digest('base64url')
      .slice(0, 14)
  }
  // A separate deterministic namespace leaves deck order and copy handles
  // unchanged. Opaque keys cannot reveal a count of intervening decisions.
  cardAction(p: Piece, kind: CardAction['kind']): CardAction | undefined {
    if (!publicCard(p) || this.sourceAudience(p)) return
    const key = createHmac('sha256', this.seed)
      .update(`action/${this.actionIndex++}/${kind}/${p.uid}`)
      .digest('base64url').slice(0, 14)
    return Object.freeze({ key, kind, id: p.id, uid: p.uid })
  }
  disclose() {
    this.disclosure++
  }
  random(n: number, visible = true) {
    if (n < 1 || n > 4294967296) throw Error('Invalid random domain')
    let v
    do {
      v = createHmac('sha256', this.seed)
        .update('sample' + this.randomIndex++)
        .digest()
        .readUInt32LE(0)
    } while (v >= 4294967296 - (4294967296 % n))
    if (visible) this.disclose()
    return v % n
  }
  shuffle(side: Side, batch?: ShuffleBatch | 'opening') {
    const d = this[side].deck
    for (let n = d.length - 1; n > 0; --n) {
      // A shuffle doesn't expose the order. The first draw or peek will.
      const j = this.random(n + 1, false)
      ;[d[n], d[j]] = [d[j], d[n]]
    }
    for (const p of d) p.uid = this.uid()
    if (side === 'runner') this.stackInfo = { changes: this.stackInfo.changes + 1 }
    // Opening draws and mulligans already have their own presentation.
    this.transcript.shuffle(side, this.resources.publicOrigin(), batch)
  }
  private makePiece(id: string, owner: Side, zone = 'deck'): Piece {
    if (!registry[id]) throw Error('Unsupported card: ' + id)
    return new Piece({
      id,
      card: cards[id],
      uid: this.uid(),
      owner,
      zone,
      counters: bag(),
      marks: bag(),
      installed: -1,
    }, zone === 'scored' ? 'faceup' : 'facedown')
  }
  createEvent(id: string, host?: Piece) {
    if (cards[id]?.type !== 'event') throw Error('Expected a Runner event')
    const p = this.makePiece(id, 'runner', 'other')
    p.marks.created = 1
    if (host) this.host(host, p, false)
    else this.move(p, 'hand')
  }
  private player(deck: Deck, scoredAgenda?: string): PlayerState {
    const piece = (id: string, zone = 'deck') => this.makePiece(id, deck.side, zone)
    return {
      identity: piece(deck.identity, 'identity'),
      deck: deckCopies(deck.cards).map(id => piece(id)),
      hand: [],
      discard: [],
      // The scenario grants this agenda outside the shuffled list. Its
      // static effects apply, but no score event or on-score draw occurs.
      scored: scoredAgenda ? [piece(scoredAgenda, 'scored')] : [],
      other: [],
      credits: 5,
      clicks: 0,
      tags: 0,
      badPub: 0,
      core: 0,
      points: scoredAgenda ? cards[scoredAgenda].points ?? 0 : 0,
      extraPoints: 0,
    }
  }
  // Use visibility at the start of the ability, even if its source has
  // since left play. Avoid repeating a card already named as the target.
  attribution(target?: Piece, source?: Piece | Piece[], publicPrints?: CardTitle[]) {
    if (target && Array.isArray(source)) source = source.filter(p => p !== target)
    else if (target && (source ?? this.resources.publicOrigin()) === target) source = []
    return this.resources.attribution(source, publicPrints)
  }
  log(text: L.StructuredLog, audience?: Side) {
    this.transcript.append(text, audience)
    if (audience) this.disclose()
  }
  // Rules that group receipts need an actual event. Prose alone cannot
  // own a payment, become a parent effect or advance the event stream.
  effect(type: EffectType, text: L.StructuredLog, origin?: LogOrigin) {
    return this.transcript.append(text, undefined, { kind: 'effect', type }, origin)
  }
  claimPayment(entry: EventRef) {
    this.resources.claimIncluded(entry)
  }
  logPlayNote(p: Piece, note: L.Message) {
    this.transcript.playNote(p, note)
  }
  logBoard(detail: BoardDetail | BoardDetail[], text: L.StructuredLog, source?: Piece | Piece[]) {
    const origin = !Array.isArray(detail) && detail.kind === 'rez'
      ? this.resources.actionOrigin('rez', detail.uid) : this.resources.originOf(source)
    const entry = this.effect('board', text, origin)
    this.transcript.resolving(entry, this.resources.publicOrigin())
    if (Array.isArray(detail)) for (const item of detail) this.transcript.detail(entry, item)
    else this.transcript.detail(entry, detail)
    return entry
  }
  // Smart timing reports a forced selection to its owner. That reminder
  // of an existing choice is different from a private peek or scout report.
  logSelection(side: Side, text: L.StructuredLog, source?: Piece[]) {
    this.transcript.append(text, side, undefined, source && this.resources.originOf(source))
  }
  report(event: PlayEvent, text: L.StructuredLog, audience?: undefined, detail?: BoardDetail, origin?: LogOrigin): EventRef
  report(event: PlayEvent, text: L.StructuredLog, audience?: Side, detail?: BoardDetail, origin?: LogOrigin): EventRef | undefined
  report(event: PlayEvent, text: L.StructuredLog, audience?: Side, detail?: BoardDetail, origin?: LogOrigin) {
    origin ??= this.resources.eventOrigin(event)
    if (!audience && event.kind !== 'look') {
      const action = event.kind === 'play' ? event.action : originAction(origin)
      const outcome = action ? { ...event, action } : event
      this.moveOutcomes.push(outcome)
      event = outcome
    }
    const entry = this.transcript.append(text, audience, event, origin)
    if (audience || event.kind === 'reveal') this.disclose()
    if (!entry) return
    if (detail) this.transcript.detail(entry, detail)
    if (event.kind === 'psi' || event.kind === 'trace') {
      if (event.runner) this.resources.claim(entry, event.kind)
      if (event.corp) this.resources.claim(entry, event.kind)
    }
    return entry
  }
  turnFace(p: Piece, faceup: boolean) { this.transcript.turnFace(p, faceup) }
  lookAtTop(deck: Side, top: Piece[], { side = deck, text, revealed, publicCount }: LookOptions = {}) {
    text ??= L.event(deck === 'corp' ? L.text('Top of {server}', { server: L.msg('R&D') }) : L.msg('Top of stack'), L.list(top))
    this.report({ kind: 'look', side, deck, ids: top.map(p => p.id), ...(revealed && { revealed }) }, text, side)
    if (publicCount && top.length) this.transcript.peekCount(side, deck, top.length)
  }
  revealCards(side: Side, pieces: Piece[], options?: RevealOptions) {
    if (!pieces.length) return
    this.disclose()
    this.transcript.reveal(side, pieces, this.resources.publicOrigin(), options)
    if (!options?.hideOrigin) for (const p of pieces) p.rememberInstalled()
    if (!options?.hideOrigin && pieces.every(p => p.owner === 'runner' && p.zone === 'deck') &&
        this.stackInfo.revealed !== pieces[0].id)
      this.stackInfo = { changes: this.stackInfo.changes + 1, revealed: pieces[0].id }
    for (const p of pieces) this.resources.publish(p, 'expend')
    if (side === 'corp' && !this.flags.revealed) {
      this.flags.revealed = 1
      modifierCredits(this, 'revealCredit')
    }
  }
  readonly resources = new Resources(this)
  readonly cascades = new Cascades()
  readonly payments = new Payments()
  sources(side: Side, purpose: string, target?: Piece) {
    return creditSources(this, side, purpose, target)
  }
  money(side: Side, purpose = '', target?: Piece): number {
    return money(this, side, purpose, target)
  }
  // Both sides of a transfer share the payout's caption. Preserve the
  // physical ledger order even if the bank leaves play immediately.
  withdraw(p: Piece, requested: number, order?: 'poolFirst') {
    const amount = Math.min(requested, p.counters.credit || 0)
    if (!amount) return p.counters.credit || 0
    const debit = () => {
      p.counters.credit -= amount
      return this.resources.record('bank', p.owner, 'storedCredits', -amount, this.resources.card(p), { bank: p })!
    }
    const entry = !order && debit()
    const owner = gain(this, p.owner, amount, this.effectSide, p)
    const withdrawal = order ? debit() : entry
    if (owner && withdrawal) withdrawal.owner = owner
    return p.counters.credit
  }
  loadCounters(...[p, counter, amount, action]: Parameters<Game['loadCounters']>) {
    if (!amount) return
    const total = (p.counters[counter] ?? 0) + amount
    p.counters[counter] = total
    if (counter === 'virus' && amount > 0) this.noteVirus(p)
    const at = action === 'boost' ? this.resources.boostPayment() : this.resources.bankOwner(p, action)
    const detail = { kind: 'counter', uid: p.uid, counter, amount } as const
    if (at && typeof at === 'object') this.transcript.detail(at, { ...detail, initial: true })
    else this.logBoard(detail, L.counterBalance(p, counter, amount, total), p)
  }
  store(p: Piece, n: number, action?: 'install' | 'rez' | 'click' | 'play' | 'run' | 'runStart') {
    const previous = p.counters.credit || 0
    p.counters.credit = Math.max(0, previous + n)
    const owner = action === 'runStart' ? this.resources.runStart(this.run)
      : action === 'run' ? 'bank' : this.resources.bankOwner(p, action)
    const entry = this.resources.record(owner, p.owner, 'storedCredits', p.counters.credit - previous, this.resources.card(p), { bank: p })
    if (action === 'run' && entry) this.resources.launch(p, entry)
    return p.counters.credit
  }
  placeAdvancement(target: Piece, amount: number, source: Piece | 'pool', receipt?: 'included') {
    target.counters.advancement = (target.counters.advancement || 0) + amount
    if (amount <= 0 || target.zone !== 'installed') return
    this.resources.placement(target.uid, amount, source)
    if (target.server && !target.host && target.card.type !== 'ice' && !this.flags['advancedRoot:' + target.server] &&
        this.deckIncludes('corp', d => !!d.firstRootAdvanceIncome)) {
      this.flags['advancedRoot:' + target.server] = 1
      for (const p of this.activeCards('corp')) {
        const reward = def(p).firstRootAdvanceIncome
        if (p.server === target.server && reward) this.gain('corp', reward, p)
      }
    }
    if (receipt) return
    const counter = L.counter(amount, 'advancement')
    const effect = isVisible('spectator', target)
      ? L.text('Corp places {counter} on {card}', { counter, card: L.card(target) })
      : L.text('Corp places {counter} on a facedown card', { counter })
    // A moved counter can come from a different card than the ability moving it.
    const cause = this.effectSource ?? (source === 'pool' ? undefined : source)
    return this.logBoard({ kind: 'counter', uid: target.uid, counter: 'advancement', amount }, L.corp(effect, ...this.attribution(target, cause)), cause)
  }
  moveAdvancement(from: Piece, target: Piece, amount: number) {
    from.counters.advancement -= amount
    const entry = this.placeAdvancement(target, amount, from)
    if (entry) this.transcript.detail(entry, { kind: 'counter', uid: from.uid, counter: 'advancement', amount: -amount })
  }
  gain(side: Side, n: number, source?: Piece | string, receipt?: GainReceipt) {
    gain(this, side, n, this.effectSide, source, receipt)
  }
  changeClicks(side: Side, amount: number, source: Piece | null = this.effectSource ?? null, receipt?: 'included') {
    if (!amount) return
    this.resources.click(side, this[side].clicks, amount, source)
    this[side].clicks += amount
    if (side === 'runner' && amount < 0 && this.run) {
      if (duringRun(this) && (this.deckIncludes('corp', d => !!d.tracksRunClickLoss) ||
          this.deckIncludes('runner', d => !!d.tracksRunClickLoss) || this.rig.some(t => def(t).tracksRunClickLoss)))
        this.run.flags.clickLost = (this.run.flags.clickLost || 0) - amount
      if (duringRun(this) && !this.flags.firstRunClickLost) {
        this.flags.firstRunClickLost = 1
        if (this.observes('firstRunClickLost')) this.payments.note('firstRunClickLost')
      }
      for (const p of this.activeCards('corp')) {
        if (p.server === this.run.server) def(p).onRunClickLoss?.(this, p)
      }
    }
    // Paying a click during a turn-start run also rules out priority cards (CR 1.11.4).
    if (side === this.active && this.flags.actionPhase === 0 && receipt === 'included' && amount < 0)
      this.flags.spentBeforeActions = 1
    if (side === 'runner' && this.active === side && receipt === 'included' && amount < 0 &&
        !this.flags.firstClickSpent && this.deckIncludes('corp', d => !!d.onFirstRunnerSpend)) {
      this.flags.firstClickSpent = 1
      for (const p of this.activeCards('corp')) def(p).onFirstRunnerSpend?.(this, p, !!this.currentAction)
    }
    if (side === 'runner' && amount < 0 && !receipt && (this.mod('refundLostClick') ||
        this.deckIncludes('runner', d => !!d.mod?.refundLostClick))) {
      const n = this.flags.clickLoss = (this.flags.clickLoss || 0) + 1
      if (n === 1 || n === 2 && this.mod('repeatGenetics')) {
        for (const t of this.activeCards('runner')) {
          const refund = this.abilitiesOf(t).mod?.refundLostClick?.(this, t)
          if (refund) this.changeClicks(side, refund, t)
        }
      }
    }
    if (side === 'runner' && amount > 0 && duringRun(this))
      this.flags.gainedRunClick = (this.flags.gainedRunClick || 0) + 1
    if (!receipt)
      this.logBoard({ kind: 'clicks', side, amount }, L.lower(L.line(side, 'economy', L.changeClicks(side, amount), ...this.resources.attribution(source ?? undefined))), source ?? undefined)
  }
  spendClicks(side: Side, amount: number, source: Piece | Piece[]) {
    if (!amount) return
    const card = Array.isArray(source) ? (source.length === 1 ? source[0] : null) : source
    this.changeClicks(side, -amount, card, 'included')
    const entry = this.logBoard({ kind: 'clicks', side, amount: -amount }, L.lower(L.line(side, 'economy', L.text(side === 'corp' ? 'Corp spends {clicks}' : 'Runner spends {clicks}',
      { clicks: L.clicks(amount) }), ...this.resources.attribution(source))), source)
    if (card) this.resources.anchor(card, 'click', entry)
  }
  gainFrom(source: Piece, n: number): Flow {
    return gainFrom(this, source, n)
  }
  fund(side: Side, amount: number, options: FundingOptions = {}): Flow {
    const payment = { side, amount, ...options }
    if ('clicks' in options && options.clicks && !Payments.deferredClicks(this, payment))
      this.changeClicks(side, -options.clicks, undefined, 'included')
    return this.payments.fund(this, payment)
  }
  payFee(amount: number, fees: Piece[], kind: 'steal' | 'run'): Flow {
    return this.payments.fund(this, { side: 'runner', amount, purpose: kind, fees })
  }
  installed(side: Side) {
    if (side === 'runner') return this.rig.slice()
    const cards: Piece[] = []
    this.appendServerCards(cards, false)
    return cards
  }
  activeCorpInstall(p: Piece) {
    return p.zone === 'installed' && (p.rezzed || !!def(p).faceup) && !this.blankRoot(p)
  }
  private appendServerCards(cards: Piece[], activeOnly: boolean) {
    const append = (zone: Piece[]) => {
      for (const p of zone)
        if (!activeOnly || this.activeCorpInstall(p)) cards.push(p)
    }
    for (const p of this.corp.other)
      if (p.host && p.zone === 'installed' && (!activeOnly || this.activeCorpInstall(p))) cards.push(p)
    for (const server of this.servers) {
      append(server.ice)
      append(server.root)
    }
  }
  subtype(p: Piece, type: string) {
    return cardSubtype(this, p, type)
  }
  hosted(host: Piece) {
    const children: Piece[] = []
    for (const zone of [this.rig, this.runner.other, this.corp.other])
      for (const p of zone) if (p.host === host) children.push(p)
    return children
  }
  hostIdentity(p: Piece, id: string) {
    const card = this.makePiece(id, 'runner', 'other')
    this.host(p, card)
    card.marks.guestIdentity = 1
  }
  host(host: Piece, p: Piece, faceup = true) {
    if (this.heapLocked(p)) return
    const fromHand = !faceup && p.zone === 'hand' ? { side: p.owner, uid: p.uid } : undefined
    const caption = this.placeOnHost(host, p, faceup, 'hosted')
    this.logBoard({ kind: 'move', uid: p.uid, host: host.uid, ...(fromHand && { fromHand }) }, caption, host)
  }
  placeOnHost(host: Piece, p: Piece, faceup: boolean, zone: 'hosted' | 'installed') {
    const playing = p.marks.resolving
    this.move(p, 'other')
    p.zone = zone
    p.faceup = faceup
    p.host = host
    if (!playing && zone === 'hosted') noteStorage(this, p)
    if (!faceup) p.uid = this.uid()
    return this.hostCaption(host, p, host)
  }
  rehost(host: Piece, p: Piece, source = p) {
    attachInstalled(p, host)
    this.logBoard({ kind: 'move', uid: p.uid, host: host.uid }, this.hostCaption(host, p, source), source)
  }
  private hostCaption(host: Piece, p: Piece, source: Piece) {
    const card = isVisible('spectator', host) ? L.card(host)
      : host.card.type === 'ice' && host.server ? L.msg('ice on {0}', serverName(serverLabel(host.server))) : L.msg('Facedown card')
    const message = publicCard(p) ? L.text('{card} hosts {card2}', { card, card2: L.card(p) })
      : L.text('{card} hosts a facedown card', { card })
    const via = source !== p && source !== host && publicCard(source) ? [L.card(source)] : []
    return L.line(source.owner, 'other', message, ...via)
  }
  movedDuringAccess(p: Piece) {
    return this.accessing?.piece === p && this.accessing.access.from !== accessOrigin(p)
  }
  accessDamage() { return !!this.incoming?.id && this.incoming.id === this.accessing?.piece.id }
  // A card can leave its original zone before the access ends, e.g. when
  // hosted on Film Critic. The root of Archives is outside the discard pile.
  accessedInArchives(p: Piece) {
    if (this.cardPoolVersion < 7 || this.accessing?.piece !== p) return p.zone === 'discard'
    return this.accessing.access.from === 'archives' && !this.accessedRoot
  }
  // Paying a trash cost need not trash the accessed card (Salsette Slums).
  // Credits restricted to actually trashing cards do not use this test.
  paysTrashCost(purpose: string, target?: Piece, type?: string) {
    if (purpose === 'ability' && target && def(target).paysAccessTrashCost && this.accessing) {
      target = this.accessing.piece
      purpose = 'trash'
    }
    return purpose === 'trash' && (!type || target?.card.type === type)
  }
  blankRoot(p: Piece) {
    if (p.card.unique && (p.card.type === 'asset' || p.card.type === 'upgrade') && !sub(p, 'region') &&
        this.runner.other.some(t => t.marks.resolving && def(t).blanksUniqueRoot)) return true
    return (
      !!this.run?.flags.blankRoot &&
      duringRun(this) &&
      p.zone === 'installed' &&
      p.server === this.run.server &&
      p.card.type !== 'ice'
    )
  }
  // Losing all abilities also removes text that would function on an
  // inactive card, such as access triggers and additional costs (CR 9.1.9a).
  abilitiesOf(p: Piece): Definition {
    return this.blankRoot(p) ? {} : def(p)
  }
  deckIncludes(side: Side, accepts: (rule: Definition) => boolean) {
    return Object.keys(this.lists[side]).some(id => this.lists[side][id] > 0 && accepts(registry[id]))
  }
  activeCards(side?: Side): Piece[] {
    // Callers append other eligible sources or resolve effects that change zones.
    // Build a fresh snapshot in active-player order without copying each zone.
    const reading = projecting.get(this)
    if (reading) return reading.active[side ?? 'both'].slice()
    const cards: Piece[] = []
    this.appendActiveCards(cards, side ?? this.active)
    if (!side) this.appendActiveCards(cards, other(this.active))
    return cards
  }
  private appendActiveCards(cards: Piece[], side: Side) {
    if (!this.flags.blank && !this[other(side)].other.some(p => p.marks.resolving && def(p).blanksOpponent))
      cards.push(this[side].identity)
    if (side === 'runner') {
      for (const p of this.rig) if (p.faceup) cards.push(p)
    } else {
      this.appendServerCards(cards, true)
      for (const p of this.corp.scored) cards.push(p)
      for (const p of this.runner.scored) if (runnerScoreActive(this, def(p))) cards.push(p)
    }
    for (const p of this[side].other) {
      if (p.marks.resolving || p.host && (
        def(p).hostedCondition && (this.timingVersion < 12 || isHostedCondition(p)) ||
        p.marks.guestIdentity && def(p.host).hostsIdentity
      )) cards.push(p)
    }
  }
  protectedBy(p: Piece) {
    const r = this.run
    if (!r || !duringRun(this)) return
    // A hidden title cannot prevent blind trashing. During an access the
    // Runner knows the card, even when the Corp does not.
    if (this.reveal !== p && !isVisible('runner', p)) return
    return r.protectedAccess?.card === p ? r.protectedAccess.source : r.protectedTitles?.get(p.id)
  }
  mod(key: string, target?: Piece, side?: Side, contribute?: ModifierObserver): number {
    if (key === 'noSteal' && target && this.flags['lockSteal:' + target.id]) return 1
    if (key === 'preventBreak' && target && ['sentry', 'code gate', 'barrier'].some(type =>
      this.flags['blockSubtype:' + type] && this.subtype(target, type))) return 1
    if (key === 'cannotTrash' && target?.owner === 'corp') {
      if ((this.run?.flags.noTrash && duringRun(this)) || this.protectedBy(target)) return 1
    }
    let total = key === 'rezCost' && this.heist ? -this.heist.rezDiscount(this, target, contribute) : 0
    if (key === 'trashCost' && target?.card.type === 'asset' && duringRun(this))
      total += this.run!.flags.assetTrashTax || 0
    if (this.heist?.effects) total += this.heist.effects.mod(key, target, contribute)
    const candidates = !side && !this.run?.persistent?.length ? projecting.get(this)?.modifiers : undefined
    for (const p of candidates ?? modifierSources(this, key, side)) {
      const value = def(p).mod?.[key]?.(this, p, target) ?? 0
      if (value < 0 && key === 'strength' && target?.rezzed && def(target).cannotLower) continue
      if (value) contribute?.(p, value)
      total += value
    }
    return total
  }
  spendBreakCounter(p: Piece, counter: 'power' | 'virus', n = 1) {
    if (p.zone === 'discard') return
    const spent = Math.min(n, p.counters[counter] ?? 0)
    if (!spent) return
    p.counters[counter] -= spent
    this.transcript.breakCost = {
      origin: this.resources.effectOrigin(p),
      detail: { kind: 'counter', uid: p.uid, counter, amount: -spent }, card: activePrint(p),
    }
  }
  boost(p: Piece, change: number | (() => void), payment?: EventRef) {
    const r = this.run
    const ice = r?.phase === 'encounter-ice' ? r.ice : undefined
    // Funding can suspend a shortcut. Measure each resolved activation
    // while both cards are public, before temporary strength expires.
    const from = ice?.rezzed && ice.installedOrEncountered &&
      p.owner === 'runner' && p.zone === 'installed' && p.faceup
      ? this.strength(p) : undefined
    if (typeof change === 'number' && change < 0 && p.rezzed && def(p).cannotLower) return
    if (typeof change === 'number' && change > 0) firstBreakerIncrease(this, p)
    const pumpRun = def(p).breaker?.pumpRun || r?.flags['pumpRun:' + p.uid]
    const pumpTurn = typeof change === 'number' && change > 0 && this.mod('turnPump', p)
    if (typeof change === 'function') change()
    else if (pumpTurn) {
      p.marks.extendedBoost = (p.marks.boostTurn === this.serial ? p.marks.extendedBoost || 0 : 0) + change
      p.marks.boostTurn = this.serial
    }
    else if (r && pumpRun) {
      const key = 'strength:' + p.uid
      r.flags[key] = (r.flags[key] || 0) + change
    }
    else if (r?.phase === 'encounter-ice') r.boosts[p.uid] = (r.boosts[p.uid] || 0) + change
    else if (r && this.mod('retainBoost', p)) {
      const key = 'retained:' + p.uid
      r.flags[key] = (r.flags[key] || 0) + change
    }
    payment ??= this.resources.boostPayment()
    if (typeof change === 'number' && ice) this.transcript.statLink('strength', p, change, pumpTurn ? 'turn' : pumpRun ? 'run' : 'encounter', payment)
    if (ice && from !== undefined) {
      const to = this.strength(p), target = this.strength(ice)
      if (typeof change === 'function') this.transcript.statLink('strength', p, to - from, p.uid, payment)
      if (to <= from) return
      const matched = from < target && to >= target && canPumpToBreak(this, p)
      this.transcript.boost({ source: p.uid, ice: ice.uid, from, to, ...(matched && { matched: target }) }, payment)
    }
    // Otherwise the modifier expires at the next checkpoint (CR 3.9.5d).
  }
  strength(p: Piece, contribute?: ModifierObserver) {
    return cardStrength(this, p, contribute)
  }
  handSize(side: Side, contribute?: ModifierObserver) {
    return (
      5 -
      this[side].core - (side === 'runner' ? (this.flags.handSizePenalty || 0) + (this.flags.handSizePenaltyUntilRunnerTurn || 0) : 0) +
      this.mod('handSize', this[side].identity, side, contribute) +
      this.mod('opposingHandSize', this[side].identity, other(side), contribute)
    )
  }
  memory() {
    return this.rig.reduce((sum, p) => sum + (printed(p) ? programMemory(this, p) : 0), 0)
  }
  maxMemory(contribute?: ModifierObserver) {
    return Math.max(0, 4 - memoryPenalty(this) + this.mod('mu', undefined, 'runner', contribute))
  }
  advancement(p: Piece, contribute?: ModifierObserver) {
    return Math.max(0, (p.card.advancement ?? 0) + advancementAdjustment(this, p, contribute))
  }
  finish(winner: Winner, condition: WinCondition, detail?: L.Message, origin?: LogOrigin): never {
    if (winner === this.objective?.side && !this.objective.accepts(condition)) {
      winner = other(winner)
      condition = 'wrongGoal'
      detail = undefined
    }
    this.winner = winner
    this.winCondition = condition
    origin ??= this.resources.logOrigin()
    if ('entry' in origin && !('action' in origin))
      origin = { ...origin, action: origin.entry.action ?? this.effectAction }
    this.resultOrigin = origin
    this.resultAction = originAction(origin)
    const reason = winMessage(condition)
    this.reason = L.english(detail ? L.join([reason, detail]) : reason)
    const result = L.lower(L.line(winner === 'draw' ? undefined : winner, 'result', L.msg(winner === 'draw' ? 'Game drawn' : winner === 'corp' ? 'Corp wins' : 'Runner wins'), reason, detail))
    this.transcript.from(result, origin)
    // A terminal result abandons all outstanding priority windows.
    if (this.windowDepth) {
      this.windowDepth = 0
      this.prepared = undefined
    }
    throw Halt
  }
  check(scored?: { side: Side; receipt: AgendaAward; action?: CardAction }) {
    const crossing = this.pointCrossing
    this.pointCrossing = undefined
    // An exchange can increase both scores in the same instruction.
    // Determine both totals before checking either winning threshold.
    for (const side of sides) this[side].points = pointTotal(this, this[side])
    const corpWins = this.corp.points >= winGoal(this, 'corp') && !this.mod('noCorpWin')
    const runnerWins = this.runner.points >= winGoal(this, 'runner')
    if (corpWins && runnerWins) this.finish('draw', 'simultaneousPoints')
    for (const side of sides) {
      const award = scored?.side === side ? scored.receipt : undefined
      if (award && this.objective?.collected(side, award.source, award.from))
        this.finish(side, 'puzzleSolved', undefined, award.entry && { entry: award.entry, action: scored?.action })
      if (side === 'corp' ? corpWins : runnerWins) {
        if (award) this.agendaWin = award
        if (side === 'runner') this.heist?.winningBreach(this)
        const entry = award?.entry ?? (crossing?.side === side ? crossing.entry : undefined)
        const action = award ? scored?.action : crossing?.side === side ? crossing.action : undefined
        this.finish(side, 'points', undefined, entry ? { entry, action } : { rule: 'points', action })
      }
    }
    this.servers = this.servers.filter(
      (s) => central(s.id) || s.ice.length || s.root.length || this.installs.pending.has(s),
    )
    const r = this.run
    if (r && !r.flags.offRun && !this.servers.some((s) => s.id === r.server)) {
      // CR 4.6.8e. Finish this paid window, but the queued move can never happen.
      if (!r.ended && !r.successful) r.flags.vanished = 1
      clearIntent(this, 'movement')
      if (!this.windowDepth) r.ended = true
    }
    this.mission?.check(this)
  }
  choiceMenu(
    side: Side,
    question: Message,
    choices: RuleChoice[],
    focus?: Piece,
    publicPurpose?: Action['pickPurpose'],
    context?: ChoiceContext,
  ): Decision {
    // Sign a bid against the physical card in a central access. A different
    // copy could occupy the same public encounter slot after a rewind.
    if ((context?.traceBid || context?.psiBid) && focus?.zone === 'encounter' && this.reveal?.marks === focus.marks)
      focus = this.reveal
    return {
      side,
      phase: 'choice',
      ...promptFields(question),
      focus,
      ...context,
      options: choices.map((choice) => {
        const { label, labelMessage, value, mode, creditCost, clickCost, subEffect } = choice
        // Only opt in for seat-visible domain values. Composite identities
        // (payment accounts, hidden copies) always stay in [choiceValue].
        const option: Option = { kind: 'choice', label, labelMessage, [choiceValue]: value }
        if (choice.message) option.message = choice.message
        if (choice.protectSub !== undefined) option.protectSub = choice.protectSub
        if (choice.orderSub !== undefined) option.orderSub = choice.orderSub
        if (choice.amountOffer) option.amountOffer = choice.amountOffer
        if (choice.terms) option.terms = choice.terms
        if (publicPurpose) option.pickPurpose = publicPurpose
        if (mode !== undefined || publicPurpose) option.mode = mode ?? value
        if (creditCost !== undefined) option.creditCost = creditCost
        if (clickCost !== undefined) option.clickCost = clickCost
        if (subEffect) option.subEffect = subEffect
        return option
      }),
    }
  }
  choose(
    side: Side,
    question: Message,
    choices: RuleChoice[],
    focus?: Piece,
    publicPurpose?: Action['pickPurpose'],
    context?: ChoiceContext,
  ): Offer<number> {
    if (!choices.length) throw Error('No options for ' + english(question))
    const build = () => this.choiceMenu(side, question, choices, focus, publicPurpose, context)
    return reactionAnswers(this, focus, offer(build, (index, d) => {
      const value = d.options[index][choiceValue]
      const chosen = choices[index]?.value === value ? index : choices.findIndex(c => c.value === value)
      if (chosen < 0) throw new InvalidPick('Invalid or stale input')
      return chosen
    }, () => {
      if (publicPurpose !== 'run' || choices.length !== 1) return
      if (!this.manualTiming(side)) return { value: 0 }
    }))
  }
  usedOptional(side: Side, focus?: Piece) {
    if (side === 'runner' && this.run && focus?.card.type === 'hardware' && focus.zone === 'installed')
      this.payments.note('usedHardware')
  }
  yes(side: Side, question: Question, focus?: Piece, pickPurpose?: Action['pickPurpose']): Offer<boolean> {
    const { prompt, yes = msg('Yes'), yesTerms, no = msg('No'), repeatDuringBreak, paidSubCost, knownTarget } =
      'prompt' in question ? question : { prompt: question }
    // Only the effect knows whether later payments offer the same response.
    const declined = repeatDuringBreak && focus
      ? this.declinedDuringBreak : undefined
    const key = declined ? side + '/' + focus!.uid + '/' + repeatDuringBreak : ''
    return reactionAnswers(this, focus, offer(() => ({
      side, phase: 'choice', focus,
      ...promptFields(declined ? msg('{0} ({1} skips repeats during this break.)', prompt, no) : prompt),
      options: [
        { kind: 'choice', ...labeled(yes), ...(yesTerms && { terms: yesTerms }), answer: true, pickPurpose, [choiceValue]: 'yes',
          ...(knownTarget && { knownTarget }),
          ...(paidSubCost !== undefined && focus && { paidSub: paidSubOffer(this, focus, paidSubCost, !!declined) }) },
        { kind: 'choice', ...labeled(no), answer: false, pickPurpose, [choiceValue]: 'no' },
      ],
    }), (index, d) => {
      const yes = d.options[index][choiceValue] === 'yes'
      if (yes) this.usedOptional(side, focus)
      else declined?.add(key)
      return yes
    }, () => {
      if (declined?.has(key)) return { value: false }
    }))
  }
  hiddenName(p: Piece) { return english(this.hiddenMessage(p)) }
  hiddenMessage(p: Piece) {
    const s = this.servers.find((s) => s.id === p.server)
    if (!s) return msg('Facedown card')
    const i = s.ice.indexOf(p)
    const server = serverName(s.label)
    return i >= 0 ? serverSlot(server, 'ice', i + 1) : serverSlot(server, 'root', s.root.indexOf(p) + 1)
  }
  pick(
    side: Side,
    question: Message,
    pieces: Piece[],
    optional = false,
    focus?: Piece,
    details?: PickDetails,
  ): Offer<Piece | undefined> {
    // Search menus never expose deck order.
    const deck = pieces.every(p => p.zone === 'deck')
    const list = deck ? pieces.slice().sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0) : pieces
    return offer(() => this.pickMenu(side, question, list, deck, optional, focus, details), (index, d) => {
      const option = d.options[index]
      if (optional && option.mode === 'decline') return
      const selected = list[index]?.uid === option.card ? list[index] : list.find(p => p.uid === option.card)
      if (!selected) throw new InvalidPick('Invalid or stale input')
      if (optional) this.usedOptional(side, focus)
      return selected
    }, () => {
      if (!list.length && !(optional && details?.emptyHint)) return { value: undefined }
      const actor = this.current?.side
      if (actor && actor !== side && list.some(p => !isVisible(actor, p))) this.disclose()
    })
  }
  pickMenu(
    side: Side, question: Message, list: Piece[], deck: boolean, optional: boolean, focus?: Piece, details?: PickDetails,
  ): Decision {
    const options: Option[] = list.map((p) => {
      if (!details?.inspect && !isVisible(side, p)) return { kind: 'select', ...labeled(this.hiddenMessage(p)), card: p.uid }
      const a = action('select', cardName(p), p)
      if (details?.inspect || pickByTitle(this, p, focus, details)) a.pickByTitle = true
      decoratePick(this, a, p, details)
      if (details?.fromTop?.includes(p)) a.deckPosition = details.fromTop.indexOf(p) + 1
      if (details?.discardCount) a.discardCount = details.discardCount
      if (side === p.owner && details?.installDiscount !== undefined) {
        if (details.server) a.fixedServer = details.server
        const host = details.installHost?.(p)
        quoteInstall(this, a, host ? p.snapshot({ host }) : p, details.installDiscount, details.server)
        if (details.inwardFrom && a.serverInstall) a.serverInstall.inwardFrom = details.inwardFrom
      }
      return a
    })
    if (details?.verb) for (const a of options) a.pickVerb ??= details.verb
    if (optional) options.push({
      kind: 'choice', ...labeled(typeof details?.declineLabel === 'object' ? details.declineLabel
        : details?.declineLabel !== undefined ? L.msg(catalogKey(details.declineLabel))
        : L.msg(deck && !details?.fromTop ? 'Shuffle only' : 'Decline')),
      mode: 'decline', [choiceValue]: 'decline',
      defaultDecline: !details?.declineLabel && !(deck && !details?.fromTop),
    })
    const purpose = details?.purpose ?? (details?.installDiscount !== undefined ? 'install' : undefined)
    if (purpose) for (const a of options) a.pickPurpose = purpose
    // Seeing the loss or the price is part of the decision. The last
    // target of an order the player already submitted needs no extra stop.
    const reviewTarget = options.length === 1 && !details?.progress?.picked.length && (
      purpose === 'replace' || purpose === 'forfeit' || purpose === 'trash' || purpose === 'discard' ||
      (!!options[0].installCost && !details?.installQuoted) ||
      (this.timingVersion >= 6 && !!details?.reviewTarget)
    )
    return {
      side, phase: 'choice', ...promptFields(question), focus, options, reviewTarget,
      pickGroup: details?.group, ...hintFields(list.length ? details?.hint : details?.emptyHint ?? details?.hint),
      pickSteps: details?.steps, pickProgress: details?.progress,
    }
  }
  *triggers(window: ReactionWindow): Flow {
    window = this.payments.combine(window)
    if (this.payments.pending)
      return yield* Match.reactionsResolution.resolve({ g: this, window, cause: 'cost' }, this.payments.settle(this))
    return yield* this.resolveWindow(window)
  }
  private static readonly reactionsResolution = mechanic('reactions', function* (progress: ReactionsResolution): Flow {
    switch (progress.cause) {
      case 'cost': {
        const { g, window } = progress
        return yield* g.resolveWindow(window)
      }
      case 'collection': {
        const { g, window } = progress
        return yield* g.triggers(window)
      }
    }
  }, (child, state) => state.cause === 'cost' ? child.event === 'payment' : child.draw)
  private *resolveWindow(window: ReactionWindow): Flow {
    if (++this.transitions > 512) throw Error('Excessive simultaneous ability resolutions · ' + window.event)
    return yield* resolveReactions(this, window, this.delayed)
  }
  delayForTurn(p: Piece) {
    const delayed = p.snapshot({ marks: { ...p.marks, untilEndOfTurn: 1 } })
    if (this.cardPoolVersion >= 7) {
      this.flags.delayedInstances = (this.flags.delayedInstances || 0) + 1
      delayed.marks.delayedInstance = this.flags.delayedInstances
    }
    this.delayed.push(delayed)
  }
  noteVirus(p: Piece) {
    if (this.deckIncludes('runner', d => !!d.tracksVirus) ||
        this.runner.hand.some(q => def(q).tracksVirus)) p.marks.gainedVirus = this.serial
  }
  groupBreakDeclines(side: Side) {
    return !!this.declinedDuringBreak && this.policy(side, 'encounter-ice') === 'smart'
  }
  manualTiming(side: Side) {
    return this.manualWindows[side] || this.holds[side]
  }
  groupSources(side: Side) {
    return !this.manualTiming(side) && !this.objective && !this.mission && !this.heist
  }
  emit(event: string, target?: Piece): Flow {
    return this.triggers({ event, target })
  }
  successfulTrace(target: Piece, trace: NonNullable<ReactionWindow['trace']>): Flow {
    return this.triggers({ event: 'successfulTrace', target, trace })
  }
  observes(event: string, target?: Piece) {
    return observes(this, event, this.delayed, target)
  }
  controlled(
    side: Side, resolve: () => Flow, source?: Piece | AbilityName, cost?: HiddenCost,
    instruction?: { action?: CardAction; row?: CascadeRow; blocksSpend?: boolean; added?: boolean },
  ): Flow {
    const boosts = instruction && this.run?.boosts
    const subroutine = instruction && {
      row: instruction.row, boosts,
      outerAdded: boosts?.addedSub ? true as const : undefined,
      blocksSpend: instruction.blocksSpend && !this.flags.noSpend ? true as const : undefined,
    }
    return abilityFlow({
      g: this, side, source: typeof source !== 'object' ? source :
        instruction ? { ...this.resources.card(source), action: instruction.action } : this.resources.ability(source, cost),
      subroutine,
    }, () => {
      // A nested subroutine can have a different origin from its parent.
      if (boosts) boosts.addedSub = +!!instruction!.added
      return resolve()
    })
  }
  private attributed(p: Piece, resolve: () => Flow, cost?: HiddenCost) {
    return abilityFlow({ g: this, source: this.resources.card(p, cost) }, resolve)
  }
  // Re-entered outside-in on a cold resume. Only the active ability's
  // attribution is durable. Its parent's bookkeeping lives in memory.
  enterAbility({ side, source, subroutine }: Ability) {
    const { effectSide, firingIce } = this
    const receipt = this.resources.current
    const outer = this.cascades.current
    this.resources.begin(source)
    if (side) {
      // A nested reaction has its own effects, even if it fires on this ice.
      this.cascades.current = subroutine?.row
      if (subroutine?.blocksSpend) {
        this.flags.noSpend = 1
        this.spendingBlocker = this.resources.publicOrigin()
      }
      this.effectSide = side
      this.firingIce = subroutine ? this.effectSource : undefined
    }
    return () => {
      if (subroutine?.blocksSpend) {
        delete this.flags.noSpend
        this.spendingBlocker = undefined
      }
      if (subroutine?.boosts) subroutine.boosts.addedSub = +!!subroutine.outerAdded
      this.resources.current = receipt
      this.effectSide = effectSide
      this.firingIce = firingIce
      this.cascades.current = outer
    }
  }
  detach(p: Piece) {
    for (const side of sides) {
      const pl = this[side]
      for (const zone of [pl.hand, pl.deck, pl.discard, pl.scored, pl.other]) remove(zone, p)
    }
    remove(this.rig, p)
    if (p.owner === 'runner' && !this.runner.hand.length && this.observes('noGrip')) this.payments.note('noGrip')
    if (p.server) {
      const s = this.servers.find((s) => s.id === p.server)
      if (s) {
        const i = s.ice.indexOf(p)
        const r = this.run
        if (r && r.server === s.id && i >= 0 && i < r.position - 1) r.position--
        remove(s.ice, p)
        remove(s.root, p)
      }
    }
  }
  move(p: Piece, zone: 'hand' | 'deck' | 'discard' | 'other' | 'scored', side = p.owner, context?: MoveContext) {
    if (p.rezzed && def(p).noUninstall) return
    if (this.heapLocked(p)) return
    // Created copies keep their provenance after changing zones and UID.
    const created = p.marks.created
    if (created && (zone === 'deck' || zone === 'discard')) {
      this.removeFromGame(p)
      return
    }
    if (p.counters.hostedBadPub && this.activeCards('corp').includes(p)) {
      this.changeBadPublicity(p.counters.hostedBadPub, p)
      this.payments.note('badPub')
    }
    if (this.run && p.host && def(p).mod?.retainBoost && this.mod('retainBoost', p.host) === 1)
      delete this.run.flags['retained:' + p.host.uid]
    const origin = p.zone
    if (p.owner === 'runner' && (origin === 'deck' || zone === 'deck'))
      this.stackInfo = { changes: this.stackInfo.changes + 1 }
    // A heap install can reuse this UID, but restrictions imposed on the
    // previous installation must end the moment it leaves play.
    if (this.run && origin === 'installed' && p.owner === 'runner') {
      delete this.run.flags['noBreak' + p.uid]
      delete this.run.flags[p.uid]
      delete this.run.flags['retained:' + p.uid]
      delete this.run.flags['strength:' + p.uid]
      delete this.run.boosts[p.uid]
    }
    // A card picked from an unordered tutor menu was already known to
    // its owner. Blind moves from the deck (mill, set aside, host) and
    // draws expose a previously unknown position.
    if (origin === 'deck' && this.reveal !== p && this.current?.focus !== p &&
        !this.current?.options.some(a => a.card === p.uid || a.cardPick && a[choiceValue] === p.uid))
      this.disclose()
    if (origin === 'installed' && zone === 'scored' && p !== this.reveal && !isVisible('runner', p))
      this.disclose()
    if (p.counters.credit && (origin !== 'scored' || zone !== 'scored')) {
      const expiry = p.card.type === 'event' && p.marks.resolving ? this.resources.card(p) : undefined
      this.resources.record(expiry ? this.resources.bankOwner(p, 'expire') : 'movement', p.owner, 'storedCredits', -p.counters.credit, expiry, {
        bank: p, reason: expiry ? 'expired' : undefined,
      })
    }
    // "Would be added" interrupts apply before the zone changes.
    const addedToScore = zone === 'scored' ? this.abilitiesOf(p).addedToScore : undefined
    if (p.zone === 'installed' && registry[p.id].hostsIdentity)
      for (const t of this.hosted(p)) if (t.marks.guestIdentity) this.removeFromGame(t)
    if (p.rezzed) def(p).releaseTarget?.(this, p)
    if (p.zone === 'installed' && def(p).suppressHost && p.host?.marks.suppressHost)
      p.host.marks.suppressHost--
    const removed = p.zone === 'installed' && p.faceup && def(p).removeOnUninstall
    if (removed) zone = 'other'
    if (zone === 'discard' && p.marks.resolving)
      this.transcript.movement({ kind: 'resolve', side, id: p.id, uid: p.uid, destination: 'discard' }, p.playEntry, undefined, p.playAction)
    // An encounter ending on uninstall still sees the advancements the
    // encountered ice had, including any supplied by its server.
    if (origin === 'installed' && this.run?.ice === p && this.run.phase === 'encounter-ice' &&
        ((p.counters.advancement ?? 0) + this.mod('virtualAdvancements', p, 'corp')) > 0)
      this.run.boosts.advancedBeforeUninstall = 1
    this.detach(p)
    const faceup =
      zone === 'scored' ||
      zone === 'other' ||
      (zone === 'discard' && (side === 'runner' || p.rezzed || p.faceup))
    const uid = faceup ? p.uid : this.uid()
    // These batches publish their own outcomes, even across multiple choices.
    if (this.current && context !== 'draw' && context !== 'trash' && context !== 'shuffle')
      this.transcript.moved(p, zone, uid, this.resources.publicOrigin(), context)
    p.uid = uid
    p.zone = zone
    p.rezzed = false
    p.faceup = faceup
    const front = (origin === 'installed' || zone !== 'other') && registry[p.id].front
    if (front) {
      p.id = front
      p.card = cards[front]
    }
    this.heist?.moved(p)
    p.host = undefined
    // CR 1.13.13 preserves hosted counters between score areas.
    if (origin !== 'scored' || zone !== 'scored') p.counters = bag()
    if (p.playAction) delete p.playAction
    if (p.playEntry) delete p.playEntry
    p.marks = bag()
    if (created) p.marks.created = 1
    if (removed) p.marks.removed = 1
    // A replacement from the grip has to be present when the run
    // succeeds. A success reaction can return a new copy to the grip.
    if (zone === 'hand' && this.run?.successful && def(p).replacesFromGrip)
      this.run.flags['lateReplacement:' + uid] = 1
    if (zone === 'deck') this[side].deck.unshift(p)
    else this[side][zone].push(p)
    if (zone === 'discard' && side === 'corp') this.flags.addedArchives = 1
    addedToScore?.(this, p, side, origin)
  }
  heapLocked(p: Piece) {
    return p.owner === 'runner' && p.zone === 'discard' && !!this.mod('lockHeap')
  }
  removeFromGame(p: Piece, text?: L.StructuredLog) {
    if (p.rezzed && def(p).noUninstall) return
    if (this.heapLocked(p)) return
    const { owner: side, id, zone, marks, playEntry, playAction } = p
    const from = side === 'corp' ? accessOrigin(p) : undefined
    this.move(p, 'other')
    p.marks.removed = 1
    const uid = p.uid
    this.transcript.movement(marks.resolving
      ? { kind: 'resolve', side, id, uid, destination: 'removed' }
      : { kind: 'remove', side, id, uid, zone, from }, playEntry, text, playAction)
  }
  *uninstall(p: Piece, zone: 'hand' | 'deck' | 'discard' | 'other' | 'removed' | 'scored', side = p.owner): Flow {
    if (p.rezzed && def(p).noUninstall) return
    const uninstall = p.zone === 'installed' && p.faceup && this.abilitiesOf(p).uninstall
    const children = p.zone === 'scored' && zone === 'scored' ? [] : this.hosted(p).filter(t => !t.marks.guestIdentity)
    if (zone === 'removed' || (p.zone === 'installed' && p.faceup && def(p).removeOnUninstall))
      this.removeFromGame(p)
    else this.move(p, zone, side)
    if (children.length)
      return yield* Match.uninstallResolution.resolve({ g: this, p, removal: 'hosted' }, this.trashMany(children, 'game'))
    if (uninstall) return yield* Match.uninstallResolution.resolve({ g: this, p, removal: 'ability' },
      this.attributed(p, () => uninstall(this, p)))
    return yield* this.checkUninstall(p)
  }
  private static readonly uninstallResolution = mechanic('uninstall', function* (progress: UninstallResolution): Flow {
    switch (progress.removal) {
      case 'ability': case 'hosted': {
        const { g, p } = progress
        return yield* g.checkUninstall(p)
      }
      case 'memory': {
        const { g } = progress
        return yield* g.settleUninstall()
      }
    }
  }, (child, state) => state.removal === 'hosted' ? child.trash : state.removal === 'ability' ? child.ability : child.memory)
  private *checkUninstall(p: Piece): Flow {
    if (def(p).mod?.mu)
      return yield* Match.uninstallResolution.resolve({ g: this, removal: 'memory' }, enforceMemory(this))
    return yield* this.settleUninstall()
  }

  private *settleUninstall(): Flow {
    if (this.payments.pending) return yield* this.payments.settle(this)
  }
  switchIdentity(id: string) {
    const next = this.makePiece(id, 'runner', 'identity')
    this.runner.identity = next
    next.faceup = true
    this.log(L.runner(L.card(next)))
  }
  // These starting cards come from outside the deck and do not trigger installs.
  startWithUpgrade(id: string) {
    const p = this.makePiece(id, 'corp', 'other')
    this.corp.other.push(p)
    return this.installAndRez(p, Infinity)
  }
  startWithCard(id: string, side: 'runner') {
    const p = this.makePiece(id, side, 'installed')
    p.installed = this.serial
    p.faceup = true
    this.rig.push(p)
  }
  *installFacedown(cards: Piece[], source: Piece): Flow {
    for (const p of cards) {
      const zone = p.zone
      const handUid = zone === 'hand' ? p.uid : undefined
      this.detach(p)
      p.uid = this.uid()
      p.zone = 'installed'
      p.installed = this.serial
      p.faceup = false
      p.host = undefined
      this.rig.push(p)
      this.flags['install:facedown'] = 1 + (this.flags['install:facedown'] || 0)
      this.transcript.install(L.runner(L.text('Runner installs {card}', { card: L.msg('a facedown card') }), L.card(source)), p, { zone, handUid })
    }
  }
  *trashCosts(cards: Piece[]): Flow {
    return yield* this.trashBatch(cards, undefined, 'cost')
  }
  *trashAsCost(p: Piece): Flow {
    return yield* this.trashBatch([p], undefined, 'cost')
  }
  *trash(p: Piece, faceup = false, receipt?: TrashReceipt): Flow {
    return yield* this.trashBatch([p], undefined, faceup ? 'faceup' : undefined, receipt)
  }
  *trashMany(cards: Piece[], actor?: TrashActor, mode?: 'cost' | 'faceup' | 'sabotage' | 'replace' | 'unpreventable'): Flow {
    return yield* this.trashBatch(cards, actor, mode)
  }
  private *trashBatch(cards: Piece[], actor: TrashActor = this.effectSide ?? this.active,
    mode?: TrashMode | 'unpreventable', receipt?: TrashReceipt, damage?: EventRef): Flow {
    if (!cards.length) return
    // Attribution belongs to this instruction only. A prohibited trash
    // must leave the target untouched for later instructions.
    const direct = new Map(cards.map(p => [p, typeof actor === 'function' ? actor(p) : actor]))
    if (mode === 'unpreventable') {
      // Prohibitions and destination replacements still apply.
      for (const [t, who] of direct) if (who === 'corp' && this.mod('corpCannotTrash', t)) direct.delete(t)
      return yield* this.applyTrash(direct, undefined, receipt)
    }
    if (mode !== 'damage' && mode !== 'cost' && mode !== 'replace' &&
        cards.some(p => p.owner === 'runner' && p.zone === 'installed'))
      return yield* this.offerRigProtection(direct, mode, receipt)
    return yield* this.applyTrash(direct, mode, receipt, damage)
  }
  private *offerRigProtection(direct: RigProtection['direct'], mode?: TrashMode, receipt?: TrashReceipt, skipped?: string[]): Flow {
    for (const [t, who] of direct) if (who === 'corp' && this.mod('corpCannotTrash', t)) direct.delete(t)
    const pool = [...direct.keys()].filter(p => direct.get(p) !== 'game' && p.zone === 'installed' &&
      p.faceup && p.owner === 'runner')
    for (const p of this.activeCards('runner')) {
      if (skipped?.includes(p.id)) continue
      const d = this.abilitiesOf(p)
      const targets = pool.filter(t => {
        if (d.protectRigFromGrip) return direct.get(t) === 'corp' && this.runner.hand.some(q => q.card.type === t.card.type)
        if (t.card.type === 'resource') return t !== p && d.protectResourceByTrashingSelf
        if (t.card.type === 'hardware' && d.protectHardwareFor)
          return t !== p || this.money('runner', 'ability', p) >= d.protectHardwareFor
        return (t.card.type === 'hardware' || t.card.type === 'program') && d.protectRigByTrashingSelf
      })
      if (targets.length) return yield* Match.protectRig({ g: this, direct, mode, receipt, targets, p, ...(skipped && { skipped }) })
    }
    return yield* this.applyTrash(direct, mode, receipt)
  }
  private static readonly protectRig = ask({ choose: 'prevent-rig-trash' },
    ({ g, p, targets }: RigProtection) => {
      const { protectRigFromGrip, protectHardwareFor: cost } = g.abilitiesOf(p)
      let prompt: Message
      if (protectRigFromGrip) prompt = msg('Trash a card from your grip to protect one of the same type?')
      else if (!cost || g.money('runner', 'ability', p) < cost) prompt = msg('Trash {0} to protect a card?', g.protectionName(p))
      else prompt = targets.some(t => t !== p)
        ? msg('Pay {0}₡ or trash this card to protect hardware?', cost)
        : msg('Pay {0}₡ to protect this hardware?', cost)
      return g.pick('runner', prompt, targets, true, p, { verb: 'Protect' })
    },
    function* (data, protectedCard): Flow {
      const { g, p, direct, mode, receipt, skipped } = data
      if (!protectedCard) return yield* g.offerRigProtection(direct, mode, receipt, [...skipped ?? [], p.id])
      if (g.abilitiesOf(p).protectRigFromGrip) return yield* Match.gripProtection({ ...data, protectedCard })
      const cost = g.abilitiesOf(p).protectHardwareFor
      if (cost && g.money('runner', 'ability', p) >= cost)
        return yield* Match.fundProtection({ ...data, protectedCard, cost })
      return yield* Match.payProtection(data, protectedCard, 0)
    })
  private protectionName(p: Piece) {
    const copy = rigCopies(this.rig.filter(card => !card.host && card.faceup)).get(p.uid)
    return copy ? joinMessages([cardName(p), msg('#{0}', copy)], ' ') : cardName(p)
  }
  private static readonly gripProtection = ask({ choose: 'grip-protection' },
    ({ g, p, protectedCard }: RigProtection & { protectedCard: Piece }) =>
      g.pick('runner', msg('Trash from your grip to protect {0}', g.protectionName(protectedCard)),
        g.runner.hand.filter(t => t.card.type === protectedCard.card.type), false, p, { purpose: 'trash' }),
    function* ({ protectedCard, ...data }, cost): Flow {
      const { direct, g, p } = data
      direct.delete(protectedCard)
      const payment = abilityFlow({ g, side: 'runner', source: g.resources.ability(p) }, () => g.trashAsCost(cost!))
      return yield* Match.rigProtectionPaid.resolve(data, payment)
    })
  private static readonly fundProtection = ask({ choose: 'hardware-protection' },
    ({ g, p, cost, protectedCard }: RigProtection & { cost: number; protectedCard: Piece }) =>
      g.choose('runner', msg('Protect {0}', g.protectionName(protectedCard)), [
        { value: 'credit', ...labeled(msg('Pay {0}₡', cost)) },
        ...(p === protectedCard ? [] : [{ value: 'trash', ...labeled(msg('Trash {0}', g.protectionName(p))) }]),
      ], p),
    ({ protectedCard, cost, ...data }, i) => Match.payProtection(data, protectedCard, i ? 0 : cost))
  private static *payProtection(data: RigProtection, protectedCard: Piece, cost: number): Flow {
    const { g, p, direct } = data
    direct.delete(protectedCard)
    if (!cost) direct.delete(p)
    const payment = abilityFlow({ g, side: 'runner', source: g.resources.ability(p) }, () =>
      cost ? g.fund('runner', cost, { purpose: 'ability', target: p }) : g.trashAsCost(p))
    return yield* Match.rigProtectionPaid.resolve(data, payment)
  }
  private static readonly rigProtectionPaid = mechanic('rig-protection',
    ({ g, direct, mode, receipt }: RigProtection) => g.offerRigProtection(direct, mode, receipt), child => child.trash || child.paying)
  // Cards on a forfeited agenda are trashed by the game at the same
  // checkpoint. Resolve both sets of reactions under the forfeit window.
  forfeitReactions(agendas: Piece[], side: Side, hosted: Piece[]): Flow {
    const event = side === 'runner' ? 'runnerForfeit' : 'forfeit'
    if (!hosted.length && agendas.length === 1) return this.emit(event, agendas[0])
    const batch = agendas.map(target => ({ event, target }))
    if (!hosted.length) return this.triggers({ event, batch })
    return this.finishTrash(new Map(hosted.map(t => [t, 'game'])), undefined, undefined, undefined, undefined, batch)
  }
  private *applyTrash(direct: RigProtection['direct'], mode?: TrashMode, receipt?: TrashReceipt, damage?: EventRef): Flow {
    if (!direct.size) return
    for (const [p, who] of direct) {
      if ((who !== 'game' && immuneToTrash(p)) || (p.rezzed && def(p).noUninstall)) {
        direct.delete(p)
        continue
      }
      if (p.owner !== 'corp' || who !== 'runner') continue
      if (this.mod('cannotTrash', p)) {
        direct.delete(p)
        continue
      }
      if (this.reveal === p) continue
      if (!payTrashGrip(this, p)) direct.delete(p)
    }
    if (!direct.size) return
    // For "each card trashed this way", count the surviving direct targets
    // before resolving reactions or trashing their hosted cards by game rule.
    const source = this.effectSource
    if (mode !== 'cost' && source?.marks.directTrashes !== undefined)
      source.marks.directTrashes = direct.size
    const affected = new Set(direct.keys())
    // Losing a host trashes its entire tree by game rule. A child already
    // chosen by the original instruction is trashed only once.
    for (const p of affected) for (const t of this.hosted(p)) if (!t.marks.guestIdentity) affected.add(t)
    const p = this.corp.identity
    if (this.abilitiesOf(p).removeBeforeHeap && p.marks.used !== this.serial && this.activeCards('corp').includes(p)) {
      const targets = [...affected].filter(q => q.owner === 'runner' && !q.marks.removed)
      if (targets.length) return yield* Match.beforeHeap({ g: this, p, direct, targets, mode, receipt, damage })
    }
    return yield* this.finishTrash(direct, mode, receipt, damage)
  }
  private static readonly beforeHeap = ask({ choose: 'replace-heap-trash' },
    ({ g, p, targets }: RigProtection & { damage?: EventRef }) =>
      g.pick('corp', msg('Remove from game'), targets, true, p, { inspect: true, reviewTarget: true }),
    ({ g, p, direct, mode, receipt, damage }, removed) => {
      if (removed) p.marks.used = g.serial
      return g.finishTrash(direct, mode, receipt, damage, removed)
    })
  private *finishTrash(direct: RigProtection['direct'], mode?: TrashMode, receipt?: TrashReceipt, damage?: EventRef, removed?: Piece, forfeit?: Occurrence[]): Flow {
    // Count actual Corp trashes after prevention. Runner payments and
    // cards losing their host do not consume an ice's encounter limit.
    const ice = this.firingIce, r = this.run
    if (!this.legacyChoices && ice && r?.phase === 'encounter-ice' && def(ice).singleRigTrash) {
      const key = 'spent:' + ice.uid
      for (const [t, who] of direct) if (who === 'corp' && t.owner === 'runner' && t.zone === 'installed') {
        if (r.boosts[key]) direct.delete(t)
        else r.boosts[key] = 1
      }
    }
    const group = ++this.trashSerial
    const affected = new Set(direct.keys())
    for (const p of affected) for (const t of this.hosted(p)) if (!t.marks.guestIdentity) affected.add(t)
    const moved = new Map<Piece, EventRef>()
    const sabotaged: Piece[] | undefined = mode === 'sabotage' ? [] : undefined
    const receipts: Occurrence[] = [],
      retained: Piece[] = []
    const active = this.activeCards()
    const targets = [...affected].map((p) => ({ p, before: p.snapshot(), d: this.abilitiesOf(p) }))
    for (const { p, before, d } of targets) {
      const who = direct.get(p) ?? 'game'
      const prior = p.zone
      if (prior === 'installed' && p.owner === 'runner' && p.faceup && p.card.type === 'program')
        this.flags.trashedProgram = 1
      if (
        duringRun(this) &&
        who === 'runner' &&
        active.includes(p) &&
        p.rezzed &&
        d.persistent &&
        this.reveal === p
      )
        (this.run!.persistent ??= []).push(before)
      if (p === removed) this.removeFromGame(p)
      else if (d.turnDownOnTrash && prior === 'installed' && p.faceup && direct.has(p)) {
        p.faceup = false
        p.marks = bag()
      } else this.move(p, 'discard', p.owner, 'trash')
      const m = p.marks
      if (who === 'runner' && this.reveal === p) this.mission?.collected(this.accessedRoot)
      m.trashBatch = group
      if (who === 'corp' && p.card.faction === this.runner.identity.card.faction)
        this.flags.firstFactionTrash ??= group
      if (who === 'runner' && p.owner === 'corp' && prior === 'installed')
        this.flags.firstInstalledCorpTrash ??= group
      m.damage = +(mode === 'damage' && direct.has(p))
      m.fromHand = +(prior === 'hand')
      m.fromDeck = +(prior === 'deck')
      m.lastUsed = before.marks.used
      m.byCorp = +(who === 'corp')
      m.byGame = +(who === 'game')
      m.fromInstalled = +(prior === 'installed')
      if (before.server && before.owner === 'corp' && before.card.type !== 'ice' && !before.host)
        this.flags['trashedRoot:' + before.server + ':' + p.uid] = group
      if (m.fromInstalled && mode === 'cost' && direct.has(p) &&
          (!this.effectSource || this.effectSource === p) && this.activeCards('runner').some(t => def(t).tracksTrashCost))
        m.selfCost = 1
      m.wasRezzed = +before.rezzed
      m.accessTrash = +(this.reveal === p)
      if (m.fromHand || m.fromDeck) m.trashedFromHandOrDeck = 1
      if (who === 'runner') {
        if (m.fromInstalled && (active.some(t => def(t).tracksRigTrash) || this.deckIncludes('runner', d => !!d.tracksRigTrash)))
          this.flags.firstRigTrash ??= group
        if (p.owner === 'runner' && m.fromInstalled) {
          this.flags.trashedOwn = 1
          if (active.some(t => def(t).tracksFirstSelfTrash) || this.deckIncludes('runner', d => !!d.tracksFirstSelfTrash))
            this.flags.firstSelfTrash ??= group
        }
        if (p.owner === 'corp') {
          this.flags.runnerTrash = (this.flags.runnerTrash || 0) + 1
          const origin = accessOrigin(before)
          if (origin) this.flags['fromServer:' + origin + ':' + p.uid] = group
          m.runnerTrash = this.flags.runnerTrash
          if (m.accessTrash) {
            this.flags.trashedDuringAccess = 1
            if ((origin === 'hq' || origin === 'rd' || origin === 'archives') &&
                (active.some(t => def(t).tracksCentralTrash) || this.deckIncludes('runner', d => !!d.tracksCentralTrash)))
              this.flags.firstCentralAccessTrash ??= group
          }
          this.heist?.collected(p)
        }
      }
      if (mode === 'faceup' && direct.has(p)) p.faceup = true
      // Sabotage has one receipt for the Corp's losses. A simultaneous
      // hardware trash still gets its own line and flight to the Heap.
      if (sabotaged && p.owner === 'corp' && direct.has(p)) sabotaged.push(p)
      else if (!before.marks.resolving) {
        // Keep one receipt per card, including its normal trash animation.
        // The log groups identical HQ lines without disclosing those cards.
        const hand = !!m.fromHand && !m.damage && who === p.owner
        const from = hand && (who === 'corp' ? L.text('From {server}', { server: L.msg('HQ') }) : L.msg('From grip'))
        // The enclosing ability doesn't directly trash cards lost with a
        // host, to damage, or to make room for an installation.
        const via = who === 'game' || m.damage || mode === 'replace' ? [] : this.attribution(p)
        const line = L.event(p.faceup ? L.trashed(L.card(p)) : L.msg('Trashed a facedown card'), from, ...via)
        const host = !direct.has(p) && before.host && moved.get(before.host)
        const cause = host ? { entry: host } : who === 'game' ? ruleOrigin('uninstall')
          : mode === 'replace' ? ruleOrigin('install')
          : m.accessTrash && this.effectSource === p ? ruleOrigin('access-trash') : undefined
        if (m.damage && damage) this.transcript.from(line, { entry: damage })
        const entry = m.damage && damage ? damage
          : this.transcript.trash(line, before, p, direct.has(p) ? receipt : undefined, cause)
        moved.set(p, entry)
        if (!m.damage) this.transcript.resolving(entry, this.resources.publicOrigin())
        this.resources.moved(p, entry)
      }
      const intrinsic = d.when?.selfTrash?.(this, p) === false ? undefined : d.trash && true
      receipts.push({ event: 'trash', target: p, intrinsic })
      // CR 9.1.8g: a rezzed card that sees its own removal also
      // sees any other qualifying cards removed by this instruction.
      if (active.includes(p) && d.on?.trash && d.when?.trash?.(this, before, p)) retained.push(before)
    }
    if (sabotaged?.length) {
      const source = this.resources.publicOrigin()
      const hq = sabotaged.filter(p => p.marks.fromHand).length
      const action = this.effectAction
      const event: PublicOutcome = { kind: 'sabotage', side: 'corp', hq, rd: sabotaged.length - hq,
        ...(source && { source: source.id }), ...(action && { action }) }
      this.moveOutcomes.push(event)
      this.transcript.sabotage(event, sabotaged, source)
    }
    if (mode === 'damage') receipts.push({ event: 'damage' })
    // Count only direct trashes, once the entire simultaneous batch has moved.
    if (this.objective?.trashed(direct)) {
      const entry = direct.size === 1 ? moved.get(direct.keys().next().value!) : undefined
      this.finish(this.objective.side, 'puzzleSolved', undefined, entry ? { entry } : ruleOrigin('puzzle'))
    }
    this.check()
    // Both instructions trash cards, but only a trash instruction can
    // interrupt the source's trash cost. Keep the cause on the window.
    if (forfeit) receipts.push(...forfeit)
    const window = { event: forfeit?.[0]?.event ?? (mode === 'damage' ? 'damage' : 'trash'), batch: receipts, retained }
    if (this.heist?.effects && receipts.some(r => r.target?.marks.runnerTrash))
      return yield* Match.reactionsResolution.resolve({ g: this, window, cause: 'collection' }, this.heist.effects.collected(this))
    return yield* this.triggers(window)
  }

  runnerDrawLimit() {
    if (this.flags.noRunnerDraw) return 0
    return this.active === 'runner' && this.mod('limitTwoDraws')
      ? Math.max(0, 2 - (this.flags.runnerDrawn || 0)) : Infinity
  }
  private drawIntoHand(side: Side, count: number, owner?: EventRef) {
    if (side === 'runner' && (this.deckIncludes('corp', d => !!d.mod?.limitTwoDraws) || this.mod('limitTwoDraws')))
      this.flags.runnerDrawn = (this.flags.runnerDrawn || 0) + count
    this.disclose()
    const uids: string[] = []
    for (let i = 0; i < count; i++) {
      const card = this[side].deck[0]
      this.move(card, 'hand', side, 'draw')
      uids.push(card.uid)
    }
    const source = owner ? undefined : this.resources.publicOrigin()
    const entry = this.transcript.draw(side, uids, source, owner)
    if (!owner) this.transcript.resolving(entry, source)
  }
  *drawTogether(n = 1): Flow {
    if (!this.runnerDrawLimit()) return yield* this.draw('corp', n)
    return yield* this.beforeSharedDraw(this.active, n)
  }
  private *beforeSharedDraw(side: Side, n: number): Flow {
    this.flags['draw:' + side] = (this.flags['draw:' + side] || 0) + 1
    this.flags.drawing = 1
    return yield* Match.drawResolution.resolve({ g: this, side, drawing: 'both', ...(n !== 1 && { n }) }, this.emit('beforeDraw', this[side].identity))
  }
  private static readonly drawResolution = mechanic('draw', function* (progress: DrawResolution): Flow {
    switch (progress.drawing) {
      case 'both': {
        const { g, side, n = 1 } = progress
        if (side === g.active) return yield* g.beforeSharedDraw(other(side), n)
        const extra = g.flags['draw:corp'] === 1 ? g.mod('extraCorpDraw') : 0
        if (g.corp.deck.length < n + extra) g.exhausted(n + extra)
        const drawn: Occurrence[] = []
        for (const s of [g.active, side]) {
          if (!g[s].deck.length) continue
          drawn.push({ event: 'draw', target: g[s].identity })
          const cards = g[s].deck.slice(0, s === 'corp' ? n + extra : Math.min(n, g.runnerDrawLimit()))
          if (cards.some(t => g.observes('cardDrawn', t)))
            for (const target of cards) drawn.push({ event: 'cardDrawn', target })
          g.drawIntoHand(s, cards.length)
          if (s === 'corp' && extra) for (const p of cards) p.marks.extraDraw = g.serial
        }
        return yield* g.triggers({ event: 'draw', batch: drawn })
      }
      case 'individual': {
        const { g, side, n } = progress
        return yield* g.takeDraw(side, n, progress.owner)
      }
    }
  }, child => child.event === 'beforeDraw')
  private exhausted(n: number, owner?: EventRef): never {
    this.failedDraw = n
    this.finish('runner', 'exhaustion', undefined, owner ? { entry: owner } : this.resources.actionOrigin('draw'))
  }
  *draw(side: Side, n: number, owner?: EventRef): Flow {
    if (side === 'runner' && !this.runnerDrawLimit()) return
    if (n > 0 && this.serial > 0) {
      this.flags['draw:' + side] = (this.flags['draw:' + side] || 0) + 1
      this.flags.drawing = n
      return yield* Match.drawResolution.resolve({ g: this, side, n, drawing: 'individual', ...(owner && { owner }) }, this.emit('beforeDraw', this[side].identity))
    }
    return yield* this.takeDraw(side, n, owner)
  }

  private *takeDraw(side: Side, n: number, owner?: EventRef): Flow {
    const pl = this[side]
    const extra = side === 'corp' && n > 0 && this.flags['draw:corp'] === 1 ? this.mod('extraCorpDraw') : 0
    n += extra
    if (side === 'corp' && pl.deck.length < n) this.exhausted(n, owner)
    const taken = Math.min(n, pl.deck.length, side === 'runner' ? this.runnerDrawLimit() : Infinity)
    if (taken > 0) {
      const cards = pl.deck.slice(0, taken)
      publish({ kind: 'drawn', cards })
      this.drawIntoHand(side, taken, owner)
      if (extra) for (const p of cards) p.marks.extraDraw = this.serial
      if (this.serial > 0 && cards.some(t => this.observes('cardDrawn', t)))
        return yield* this.triggers({ event: 'draw', batch: [{ event: 'draw', target: pl.identity },
          ...cards.map(target => ({ event: 'cardDrawn', target }))] })
      if (this.serial > 0) return yield* this.emit('draw', pl.identity)
    }
  }
  // CR 9.2.9. Pending conditional interrupts may resolve once. Paid
  // interrupts remain available if priority returns after the other side acts.
  private damageInterrupt(p: Piece, d = def(p)) {
    if (d.on?.beforeDamage && !(d.paidPrevention && programLocked(this, p)) &&
        d.when?.beforeDamage?.(this, p) !== false) return d.on.beforeDamage
  }
  private *preventDamage(type: DamageType, corpMeat: boolean): Flow {
    if (this.runner.identity.marks.preventDamage) {
      this.log(L.runner(L.text('Prevented {damage}', { damage: L.damage(this.flags['damage:' + type], type) })))
      this.flags['damage:' + type] = 0
      return
    }
    const pending = new Map(this.activeCards().filter(p =>
      (corpMeat || !def(p).mod?.corpMeatBonus) && this.damageInterrupt(p)).map(p => [p, p.marks]))
    if (!pending.size) return
    return yield* this.offerPrevention({ g: this, type, pending, side: this.active, passes: 0, asked: new Set() })
  }
  private preventionSources({ side, asked, pending }: Prevention) {
    // An earlier prevention can fund a pending interrupt or spend its credits.
    return this.activeCards(side).filter(p => {
      const d = def(p)
      if (asked.has(p) || (!d.paidPrevention && pending.get(p) !== p.marks)) return false
      const interrupt = this.damageInterrupt(p, d)
      return interrupt && interrupt.ready?.(this, p) !== false
    })
  }
  private *offerPrevention(state: Prevention): Flow {
    const { asked, type } = state
    while (state.passes < 2 && this.flags['damage:' + type] > 0) {
      const sources = this.preventionSources(state)
      if (sources.length === 1) return yield* this.applyPrevention(state, sources[0])
      if (sources.length > 1) return yield* Match.choosePrevention({ ...state, offered: sources })
      state.passes++
      state.side = other(state.side)
      asked.clear()
    }
  }
  private static readonly preventionPicked = reply(
    ({ offered, ...state }: PreventionOffer, p: Piece | undefined) => state.g.applyPrevention(state, p!))
  // Keep the actual offer until it is answered. A later priority pass can
  // use updated prevention rules, but a read must never match them again.
  private static readonly choosePrevention = ask({ choose: 'prevent-damage' },
    ({ g, side, offered }: PreventionOffer) => g.pick(side, msg('Which damage prevention first?'), offered),
    Match.preventionPicked)
  private *applyPrevention(state: Prevention, p: Piece): Flow {
    state.asked.add(p)
    const before = this.flags['damage:' + state.type]
    // The prevention receipt follows the interrupt, after its scope ends.
    // Keep the original action even if the cost trashes the source.
    const source = this.resources.ability(p)
    const origin = source.action && { ...this.resources.cardOrigin(p), action: source.action }
    const prevent = abilityFlow({ g: this, side: state.side, source }, () => def(p).on!.beforeDamage(this, p))
    return yield* Match.damagePreventionResolution.resolve({ state, p, before, origin }, prevent)
  }
  private static readonly damagePreventionResolution = mechanic('damage-prevention',
    ({ state, p, before, origin }: { state: Prevention; p: Piece; before: number; origin?: PrivateCard }) => {
      const { g, type } = state
      const remaining = g.flags['damage:' + type]
      if (before !== remaining) {
        if (remaining > before && g.incoming) g.incoming.amount += remaining - before
        if (before > remaining) {
          const amount = before - remaining
          g.cascades.prevent({ kind: 'damage', source: p.id, amount, type })
          preventedDamage(g, p, type, amount, remaining, origin)
        }
        state.pending.delete(p)
        state.passes = 0
        g.check()
      }
      return g.offerPrevention(state)
    }, (child, { state, p, before }) => before > 0 && state.asked.has(p) &&
      child.source === p && child.parent.control?.side === state.side && child.ability)
  // Access can expose a facedown card to the Runner. The Corp cannot
  // see an unrevealed R&D access, even though it owns the card.
  sourceAudience(p: Piece): Side | 'omni' | undefined {
    if (this.reveal === p) return (this.mod('revealAccess', p) ? undefined : accessAudience(p))
    if (p.zone === 'deck') return 'omni'
    return isVisible(other(p.owner), p) ? undefined : p.owner
  }
  private incomingDamage(viewer: Viewer): View['incomingDamage'] {
    const { type, amount, id, audience } = this.incoming!
    const left = this.flags['damage:' + type]
    return {
      type, amount: left, prevented: Math.max(0, amount - left),
      ...(id && (!audience || viewer === audience || viewer === 'omni') && { source: id }),
    }
  }
  *damage(amount: number | DamageFormula, type: DamageType = 'net', from?: Piece | { entry: EventRef }, cost = false, preventable = true): Flow {
    let n = typeof amount === 'number' ? amount : amount.base + amount.bonus
    const corpMeat = !cost && type === 'meat' && n > 0 && (this.effectSide ?? (from && 'owner' in from && from.owner)) === 'corp'
    // Mandatory increases still affect an unpreventable hit. Otherwise
    // The Cleaners resolves in priority order with prevention interrupts.
    if (corpMeat && !preventable) n += this.mod('corpMeatBonus')
    this.flags.damageBatch = (this.flags.damageBatch || 0) + 1
    if (n <= 0) return
    if (!cost && type === 'net' && this.run && !this.run.flags.firstCorpNet &&
        (this.effectSide ?? (from && 'owner' in from && from.owner)) === 'corp' &&
        (this.deckIncludes('corp', d => !!d.firstNetThisRun) || this.servers.some(s => s.root.some(p => def(p).firstNetThisRun))))
      this.run.flags.firstCorpNet = this.flags.damageBatch
    // A first-damage interrupt counts earlier attempts even before installation.
    if (this.rig.some(p => def(p).firstDamage === type) ||
        this.deckIncludes('runner', d => d.firstDamage === type))
      this.flags['attempt:' + type] = (this.flags['attempt:' + type] || 0) + 1
    if (type === 'core' && (this.mod('firstCoreBonus') || this.deckIncludes('corp', d => !!d.mod?.firstCoreBonus))) {
      if (!cost && !this.flags.attemptedCore) n += this.mod('firstCoreBonus')
      this.flags.attemptedCore = 1
    }
    const source = from && 'id' in from ? from : undefined
    // Snapshot disclosure and the exact play or firing subroutine before
    // prevention can move the card or change the current ability.
    const cause = source && this.resources.effectOrigin(source)
    const audience = cause?.audience
    const entry = source && !audience ? this.firingEntry(source) : undefined
    const origin = from && 'entry' in from ? from : source && {
      id: source.id, title: activePrint(source).title, audience,
      slot: source.zone === 'installed' && cause?.visible.uid === source.uid ? source.uid : undefined,
      cause: entry ? { entry, action: cause?.action } : cause,
    }
    const key = 'damage:' + type
    const previous = this.flags[key] || 0
    this.flags[key] = n
    const data = { g: this, type, previous, origin, formula: typeof amount === 'number' ? undefined : amount }
    if (cost || !preventable) return yield* this.sufferDamage(data, cost)
    const outer = this.incoming
    this.incoming = { type, amount: n, id: source?.id, audience }
    return yield* Match.damageResolution.resolve({ ...data, outer }, this.preventDamage(type, corpMeat))
  }
  private static readonly damageResolution = mechanic('damage', (data: Damage & { outer?: Match['incoming'] }) => data.g.sufferDamage(data, false), (child, data) =>
    child.choice === 'prevent-damage' ? Reflect.get(child.selection, 'type') === data.type :
    child.mechanic === 'damage-prevention' && child.selection.state?.type === data.type,
    ({ g, outer }) => { g.incoming = outer })
  private static readonly chooseDamageLoss = ask({ choose: 'select-net-damage' },
    ({ g }: Damage & { cost: boolean }) => g.pick('corp', msg('Trash a card from the grip'), g.runner.hand, false,
      g.corp.identity, { inspect: true, reviewTarget: true, purpose: 'trash' }),
    (data, card) => data.g.applyDamage(data, data.cost, card))
  private static readonly inspectDamage = ask({ choose: 'inspect-net-damage' },
    ({ g }: Damage & { cost: boolean }) => g.yes('corp', msg('Use your identity now?'), g.corp.identity, 'optional'),
    function* (data, yes): Flow {
      if (!yes) return yield* data.g.applyDamage(data, data.cost)
      data.g.disclose()
      return yield* Match.chooseDamageLoss(data)
    })
  private *sufferDamage(data: Damage, cost: boolean): Flow {
    const n = this.flags['damage:' + data.type]
    if (n > 0 && data.type === 'net' && def(this.corp.identity).mod?.chooseFirstNet && !this.flags.sufferedNet) {
      this.flags.sufferedNet = 1
      if (n <= this.runner.hand.length && this.mod('chooseFirstNet'))
        return yield* Match.inspectDamage({ g: this, type: data.type, origin: data.origin, formula: data.formula, previous: data.previous, cost })
    }
    return yield* this.applyDamage(data, cost)
  }
  private static readonly chooseRunnerDamage = ask({ choose: 'select-runner-damage' },
    ({ g, selected, type }: Damage & { cost: boolean; selected: Piece[] }) =>
      g.pick('runner', L.msg('Trash a card from the grip'), g.runner.hand.filter(p => !selected.includes(p)), false,
        g.rig.find(p => !!def(p).mod?.selectDamage), { purpose: 'trash', hint: L.damage(g.flags['damage:' + type] - selected.length, type) }),
    function* (data, card): Flow {
      if (card) data.selected.push(card)
      if (data.selected.length < data.g.flags['damage:' + data.type]) return yield* Match.chooseRunnerDamage(data)
      return yield* data.g.applyDamage(data, data.cost, undefined, data.selected)
    })
  private *applyDamage({ type, previous, origin, formula }: Damage, cost: boolean, chosen?: Piece, selected?: Piece[]): Flow {
    const key = 'damage:' + type
    const n = this.flags[key] > this.runner.hand.length && this.mod('cannotFlatline')
      ? this.runner.hand.length : this.flags[key]
    if (!selected && n > (chosen ? 1 : 0) && n < this.runner.hand.length && this.mod('selectDamage'))
      return yield* Match.chooseRunnerDamage({ g: this, type, previous, origin, formula, cost, selected: chosen ? [chosen] : [] })
    const lost: Piece[] = selected || []
    this.flags[key] = previous
    const grip = this.runner.hand.length
    const lethal = n > grip
    // Sample without replacement before any card moves or ability resolves.
    if (!lethal && n) {
      const hand = this.runner.hand.slice()
      if (chosen) lost.push(hand.splice(hand.indexOf(chosen), 1)[0])
      while (lost.length < n) lost.push(hand.splice(this.random(hand.length), 1)[0])
    }
    const hit = this.transcript.damage(n, type, lost, origin, lethal ? { grip, tags: this.runner.tags } : undefined,
      formula)
    if (n && !cost && origin && 'id' in origin && cards[origin.id].side === 'corp' &&
        (this.rig.some(p => def(p).tracksCorpDamage) || this.deckIncludes('runner', d => !!d.tracksCorpDamage)))
      this.flags.corpDamaged = 1
    if (n) this.cascades.effect({ kind: 'damage', type, amount: n })
    if (lethal) {
      const card = origin && 'id' in origin ? origin : undefined
      this.fatal = { kind: 'damage', type, amount: n, grip, tags: this.runner.tags,
        ...(card && { source: card.id, audience: card.audience }) }
      this.finish('corp', 'flatline', undefined, { entry: hit, action: card?.cause?.action })
    }
    if (type === 'core' && n) {
      this.runner.core += n
      this.transcript.statLink('handSize', 'runner', -n, 'core-damage', hit)
    }
    publish({ kind: 'damage', cards: lost })
    if (n) {
      const actor = cost ? 'runner' : this.effectSide ?? this.active
      if (this.rig.some(t => def(t).tracksDamageCount) || this.deckIncludes('runner', d => !!d.tracksDamageCount))
        this.flags.damageTaken = (this.flags.damageTaken || 0) + 1
      if (this.rig.some(t => def(t).tracksDamagePoints) || this.deckIncludes('runner', d => !!d.tracksDamagePoints)) {
        this.flags.damagePoints = (this.flags.damagePoints || 0) + n
        this.flags.damageWindow = this.windowDepth + 1
      }
      if (type === 'meat' && (this.rig.some(t => def(t).tracksMeatDamage) || this.deckIncludes('runner', d => !!d.tracksMeatDamage))) this.flags.sufferedMeat = 1
      this.flags.netDamage = +(type === 'net')
      this.flags.coreDamage = +(type === 'core')
      this.flags.damageByCorp = +(actor === 'corp')
      return yield* this.trashBatch(lost, actor, 'damage', undefined, hit)
    }
  }

  *tag(n: number, asCost = false, source?: Piece): Flow {
    // Tag prevention may move the source. Preserve only the identity that
    // was public when the tags were announced.
    const announcedBy = this.resources.publicOrigin(source)
    if (n) this.flags.attemptTags = (this.flags.attemptTags || 0) + 1
    this.flags.tagsOffered = n
    this.flags.incomingTags = n
    if (asCost) return yield* this.takeTags(source, announcedBy)
    const shield = this.runner.identity.marks.preventNextTag
    if (n && shield !== undefined && this.serial <= shield + 1) {
      this.flags.incomingTags = Math.max(0, n - this.runner.identity.marks.shields)
      delete this.runner.identity.marks.preventNextTag
      delete this.runner.identity.marks.shields
    }
    return yield* Match.tagResolution.resolve({ g: this, source, announcedBy }, this.emit('beforeTag'))
  }
  private static readonly tagResolution = mechanic('tag', ({ g, source, announcedBy }: Table & { source?: Piece; announcedBy?: Piece }) => g.takeTags(source, announcedBy), child => child.event === 'beforeTag')
  private *takeTags(source?: Piece, announcedBy?: Piece): Flow {
    const n = this.flags.incomingTags
    if (n < this.flags.tagsOffered && this.observes('avoidedTag')) {
      if (n <= 0) return yield* this.emit('avoidedTag')
      this.payments.note('avoidedTag')
    }
    if (n <= 0) return
    this.flags.beforeTags = this.runner.tags + this.mod('additionalTags')
    this.runner.tags += n
    this.cascades.balance('tags', 'runner', this.runner.tags - n, this.runner.tags)
    this.mission?.begin()
    this.mission?.tagged(n)
    const entry = this.effect('tags', { ...L.line('runner', 'tags', L.text('Runner takes {tags}', { tags: L.tags(n) }), announcedBy && L.card(announcedBy)), tagChange: 'gain' }, this.resources.originOf(source))
    this.resources.record(entry, 'runner', 'tags', n, source && this.resources.cause(source))
    this.flags.tagged = (this.flags.tagged || 0) + 1
    if (!this.mission) return yield* this.emit('tag', source)
    return yield* Match.missionResolution.resolve({ g: this }, this.emit('tag', source))
  }
  private static readonly missionResolution = mechanic('mission', function* ({ g }: Table): Flow { g.mission?.resolve(g) }, child => child.event === 'tag' || child.event === 'score' || child.event === 'steal');
  *removeTags(n: number, source?: Piece, purpose?: 'basic' | 'rez' | 'endRun', price = 2): Flow {
    n = Math.min(n, this.runner.tags)
    if (n <= 0) return
    const corp = (this.effectSide ?? source?.owner) === 'corp'
    this.flags.corpRemovedTag = +corp
    this.runner.tags -= n
    this.cascades.balance('tags', 'runner', this.runner.tags + n, this.runner.tags)
    const via = source && !this.sourceAudience(source) && L.text(corp ? 'Corp uses {card}' : 'Runner uses {card}', { card: L.card(source) })
    const paid = purpose === 'basic'
    const cost = paid && L.text('{clicks} and {credits}', { clicks: L.clicks(1), credits: L.credits(price) })
    const change = L.text(purpose === 'rez' ? (via ? 'removes {tags} to rez ice' : 'Corp removes {tags} to rez ice')
      : purpose === 'endRun' ? (via ? 'removes {tags} to end the run' : 'Corp removes {tags} to end the run')
      : via ? 'removes {tags}' : corp ? 'Corp removes {tags}' : 'Runner removes {tags}', { tags: L.tags(n) })
    const entry = this.effect('tags', { ...L.line(corp ? 'corp' : 'runner', 'tags', via, change, cost), tagChange: 'loss' }, this.resources.originOf(source))
    if (paid) {
      this.claimPayment(entry)
      this.transcript.detail(entry, { kind: 'clicks', side: 'runner', amount: -1 })
    }
    this.resources.record(entry, 'runner', 'tags', -n, source && this.resources.cause(source))
    this.flags.removedTags = (this.flags.removedTags || 0) + 1
    return yield* this.emit('removeTag')
  }
  private changeBadPublicity(n: number, source?: Piece) {
    n = Math.max(-this.corp.badPub, n)
    if (!n) return
    this.corp.badPub += n
    const entry = this.effect('badPub', L.corp(L.text(n > 0 ? 'Corp takes {counter}' : 'Corp removes {counter}',
      { counter: L.text('{n} bad publicity', { n: Math.abs(n) }) }), ...this.resources.attribution(source)), this.resources.originOf(source))
    this.resources.record(entry, 'corp', 'badPub', n, source && this.resources.card(source))
    return entry
  }
  // Only taking bad publicity opens a reaction window.
  removeBadPublicity(n: number, host?: Piece) {
    const amount = Math.min(n, this.corp.badPub)
    if (amount <= 0) return
    const entry = this.changeBadPublicity(-amount)
    if (host) {
      host.counters.hostedBadPub = (host.counters.hostedBadPub ?? 0) + amount
      if (entry) this.transcript.detail(entry, { kind: 'counter', counter: 'badPub', uid: host.uid, amount, initial: true })
    }
  }
  private static readonly badPublicityResolution = mechanic('bad-publicity', function* ({ g, n }: Table & { n: number }): Flow {
    const prevented = !!g.flags.preventBadPub
    delete g.flags.preventBadPub
    if (prevented) return
    g.changeBadPublicity(n)
    return yield* g.emit('badPub')
  }, child => child.event === 'beforeBadPub');
  *badPublicity(n: number, setup?: 'initial'): Flow {
    // Starting with bad publicity is neither preventable nor taking it.
    if (setup === 'initial' && !this.legacyChoices) {
      this.changeBadPublicity(n)
      return
    }
    if (n > 0 && this.observes('beforeBadPub')) {
      return yield* Match.badPublicityResolution.resolve({ g: this, n }, this.emit('beforeBadPub'))
    }
    this.changeBadPublicity(n)
    if (n > 0) return yield* this.emit('badPub')
  }
  installServers(p: Piece) {
    return installServers(this, p)
  }
  destinations(p: Piece) {
    return destinations(this, p)
  }
  installDestination(
    p: Piece, question: Message, sites: InstallLocation[], discount = 0, split = false,
  ): Offer<string> {
    return installDestination(this, p, question, sites, discount, split)
  }
  canInstall(p: Piece, discount = 0): boolean {
    return !this.heapLocked(p) && canInstall(this, p, discount)
  }
  installAndRez(p: Piece, totalDiscount: number, source?: 'agenda', destination?: string): Flow {
    return installAndRez(this, p, totalDiscount, source, destination)
  }
  install(p: Piece, server?: string, discount = 0, position?: number): Flow {
    return install(this, p, server, discount, position)
  }
  installRevealed(p: Piece, server?: string, discount = 0): Flow {
    return install(this, p, server, discount, undefined, 'revealed')
  }
  swapCorpCard(old: Piece, next: Piece, from?: 'hq'): Flow {
    return swapCorpCard(this, old, next, from)
  }
  rezFreeGroup(group: Piece[]): Flow {
    return rezFreeGroup(this, group)
  }
  rez(p: Piece, discount?: number): Flow {
    return rez(this, p, discount)
  }
  *agenda(p: Piece, side: Side, ignoreCosts = false, origin?: ActionOrigin): Flow {
    if (side === 'corp')
      return yield* Match.agendaResolution.resolve({ g: this, p, ignoreCosts, claiming: 'beforeScore' }, this.emit('beforeScore', p))
    return yield* this.agendaCost(p, side, ignoreCosts, origin ?? this.resources.grantingAction())
  }
  private static readonly agendaResolution = mechanic('agenda', function* (progress: AgendaResolution): Flow {
    switch (progress.claiming) {
      case 'beforeScore': {
        const { g, p, ignoreCosts } = progress
        return yield* g.agendaCost(p, 'corp', ignoreCosts)
      }
      case 'cost': {
        const { claiming: _, ...data } = progress
        return yield* data.g.collectAgenda(data, true)
      }
      case 'score-area': {
        const { claiming: _, ...data } = progress
        return yield* data.g.awardAgenda(data)
      }
      case 'unblanked':
        return yield* progress.g.agendaReactions(progress.p, 'score')
      case 'heist': {
        const { g, p } = progress
        return yield* g.agendaReactions(p, 'steal')
      }
    }
  }, (child, state) =>
    state.claiming === 'beforeScore' ? child.event === 'beforeScore' :
    state.claiming === 'unblanked' ? child.event === 'unblanked' :
    state.claiming === 'cost' ? child.ability :
    state.claiming === 'heist' ? !!state.g.heistEffects?.collecting(child) : child.uninstall)
  private *agendaCost(p: Piece, side: Side, ignoreCosts: boolean, origin?: ActionOrigin): Flow {
    const score = side === 'corp'
    const counters = p.counters.advancement ?? 0
    const lastAdvance = p.marks.lastAdvance ?? null
    const excess = counters - this.advancement(p)
    const data = { g: this, p, side, counters, lastAdvance, excess, origin }
    const cost = ignoreCosts ? undefined : this.abilitiesOf(p)[score ? 'beforeScore' : 'beforeSteal']
    if (cost) {
      const pay = this.attributed(p, () => cost(this, p), score ? 'score' : 'access')
      return yield* Match.agendaResolution.resolve({ ...data, claiming: 'cost' }, pay)
    }
    return yield* this.collectAgenda(data, false)
  }

  private *collectAgenda(data: Agenda, cost: boolean): Flow {
    const { side, p } = data
    const score = side === 'corp'
    // Paying an additional cost can trash the agenda or its discount.
    if (score && cost && (p.zone !== 'installed' || (p.counters.advancement ?? 0) < this.advancement(p)))
      return
    const source = accessOrigin(p)
    this.mission?.begin()
    if (score) this.mission?.scored(this.servers.find((s) => s.id === source))
    else if (this.reveal === p) this.mission?.collected(this.accessedRoot)
    const previous = pointTotal(this, this[side])
    return yield* Match.agendaResolution.resolve({ ...data, source, previous, claiming: 'score-area' }, this.uninstall(p, 'scored', side))
  }

  private *awardAgenda({ p, side, source, origin, previous, excess, lastAdvance, counters }: Agenda & { source?: string; previous: number }): Flow {
    const score = side === 'corp'
    const event = score ? 'score' : 'steal'
    const unblanked = this.expireCurrent(other(side))
    if (score) origin ??= this.resources.grantingAction(p.uid)
    this.resources.publish(p, score ? 'score' : 'access')
    if (source) p.marks['from:' + source] = 1
    p.marks.excess = Math.max(0, excess)
    if (lastAdvance !== null) p.marks.lastAdvance = lastAdvance
    if (score && p.installed < this.serial) this.flags.scoredOlder = 1
    p.marks.advanced = counters
    this.flags[event] = (this.flags[event] ?? 0) + 1
    if (!score && source === 'archives' && this.cardPoolVersion >= 8)
      this.flags.stealArchives = (this.flags.stealArchives || 0) + 1
    this.heist?.agenda(this, p, score)
    if (!score) this.heist?.collected()
    if (!score) this.flags.stolenPoints = (this.flags.stolenPoints || 0) + (p.card.points || 0)
    if (score) this.flags.scoredPoints = (this.flags.scoredPoints || 0) + (p.card.points ?? 0)
    if (!score && this.run) this.run.stolen++
    const points = pointValue(this, p)
    const entry = this.report(
      { kind: event, side, id: p.id, uid: p.uid, from: source, points },
      L.line(side, 'score', L.text(score ? 'Corp scores {card}' : 'Runner steals {card}', { card: L.card(p) }),
        L.amount('points', L.points(points)), ...(score ? this.attribution(p) : [])),
      undefined, undefined, origin,
    )
    this.scoredCounters(p, entry)
    this.check({ side, action: originAction(origin), receipt: { source: p.id, from: source, previous, entry } })
    if (score) this.heist?.checkAudit(this, p, entry)
    if (score && unblanked)
      return yield* Match.agendaResolution.resolve({ g: this, p, claiming: 'unblanked' }, this.emit('unblanked'))
    if (!score && this.heist?.effects)
      return yield* Match.agendaResolution.resolve({ g: this, p, claiming: 'heist' }, this.heist.effects.collected(this, true))
    return yield* this.agendaReactions(p, event)
  }

  private flatline(viewer: Viewer): View['flatline'] {
    const { audience, ...result } = this.fatal!
    if (result.kind === 'damage' && audience && viewer !== audience && viewer !== 'omni') delete result.source
    return result
  }

  private winningAgenda(viewer: Viewer) {
    const { entry, ...result } = this.agendaWin!
    const at = entry?.[viewer]
    const event = entry?.events?.[viewer]
    return { ...result, ...(at && { at }), ...(event && { event }) }
  }

  private scoredCounters(p: Piece, entry: EventRef) {
    this.resources.anchor(p, 'score', entry)
    const amount = p.counters.agenda
    if (amount) this.transcript.detail(entry, { kind: 'counter', counter: 'agenda', amount, uid: p.uid, initial: true })
  }

  private *agendaReactions(p: Piece, event: 'score' | 'steal'): Flow {
    const triggers = this.triggers({ event, target: p, intrinsic: def(p)[event] && true })
    if (!this.mission) return yield* triggers
    return yield* Match.missionResolution.resolve({ g: this }, triggers)
  }
  // Direct additions and counter changes can cross the goal between
  // checkpoints. Attach their actual receipt without moving the win check
  // forward or treating a modifier as another score or steal.
  private trackPoints(side: Side) {
    const enough = () => pointTotal(this, this[side]) >= winGoal(this, side)
    if (enough()) return
    const action = this.effectAction
    return (entry: EventRef) => {
      if (enough()) this.pointCrossing = { side, entry, action }
    }
  }
  trackPointCounters(p: Piece) {
    if (p.zone === 'scored' && def(p).mod?.points)
      return this.trackPoints(this.runner.scored.includes(p) ? 'runner' : 'corp')
    if (p.zone === 'identity' && def(p).mod?.goal) return this.trackPoints(p.owner)
  }
  // A direct addition reveals the card and its actual value. It is not
  // an agenda score or steal and does not advance a mission or fire triggers.
  addToScore(p: Piece, side = p.owner, bonusPoints = 0) {
    const from = p.owner === 'corp' ? accessOrigin(p) : undefined
    const origin = this.resources.grantingAction()
    const crossing = this.trackPoints(side)
    this.move(p, 'scored', side)
    if (side === 'runner' && this.observes('runnerAddedAgenda')) this.payments.note('runnerAddedAgenda')
    if (bonusPoints) p.marks.bonusPoints = bonusPoints
    const points = pointValue(this, p)
    const entry = this.report({ kind: 'addToScore', side, id: p.id, uid: p.uid, from, points },
      L.line(side, 'score', L.text(side === 'corp' ? 'Corp adds {card} to the score area' : 'Runner adds {card} to the score area',
        { card: L.card(p) }), L.amount('points', L.points(points)), ...this.attribution(p)), undefined, undefined, origin)
    this.scoredCounters(p, entry)
    crossing?.(entry)
  }
  canScore(p: Piece): boolean {
    return scoreCandidate(p) && !scoreReason(this, p)
  }
  repeatScore(p: Piece): Flow {
    return repeatScore(this, p)
  }

  *score(p: Piece): Flow {
    if (this.canScore(p)) return yield* this.agenda(p, 'corp')
  }
  playCost(p: Piece, waiveAdditional?: true): number {
    const minimum = waiveAdditional ? 0 : this.mod('additionalPlayCost', p)
    return Math.max(minimum, (p.card.cost ?? 0) + playAdjustment(this, p, undefined, waiveAdditional))
  }
  canPlay(p: Piece) {
    return !this.heapLocked(p) && isEventOrOperation(p) && !playReason(this, p)
  }
  // Keep the cost private across choices until this copy is announced.
  // Turn flags survive recovery without changing the card's rules state.
  recordCardClicks(uid: string, cost: number) {
    this.flags['cardClicks:' + uid] = cost
  }
  takeCardClicks(p: Piece) {
    const key = 'cardClicks:' + p.uid
    const cost = this.flags[key]
    delete this.flags[key]
    return cost
  }
  *play(p: Piece, removeAfter = false): Flow {
    if (!this.canPlay(p)) return
    const interrupt = trashDiscount(this, p)
    if (interrupt) return yield* interrupt.rule.offer(this, interrupt.source, p, undefined, removeAfter)
    delete p.marks.declinedTrashDiscount
    const extra = this.flags['cardClicks:' + p.uid] ? 0 : extraClickPrice(this, p).cost
    this.changeClicks(p.owner, -extra, p, 'included')
    if (extra) this.recordCardClicks(p.uid, extra)
    return yield* this.operation(p, undefined, removeAfter)
  }
  *operation(p: Piece, fixedCost?: number, removeAfter = false, waiveAdditional?: true): Flow {
    const data = { g: this, p, removeAfter, origin: p.zone, ...(waiveAdditional && { waiveAdditional }) }
    const d = def(p)
    if (waiveAdditional && fixedCost === 0 && d.variableCost)
      return yield* this.payOperation(data, quotePrice(0, []), 0)
    if (fixedCost !== undefined && !d.variableCost)
      return yield* this.payOperation(data, quotePrice(fixedCost, []))
    const minimum = waiveAdditional ? 0 : this.mod('additionalPlayCost', p)
    const { adjustment, parts } = collectPrice(this, p, observe => playAdjustment(this, p, observe, waiveAdditional))
    if (d.variableCost) {
      if (d.variableCost(this, p, adjustment, waiveAdditional).max <= 0) return yield* this.payOperation(data, quotePrice(0, parts, minimum), 0)
      return yield* Match.chooseVariableCost({ ...data, adjustment, parts })
    }
    return yield* this.payOperation(data, quotePrice(p.card.cost ?? 0, parts, minimum))
  }
  private static readonly variableAmount = reply(
    ({ adjustment, parts, ...data }: VariableCost, x: number) => {
      // Older pending choices can have only the committed adjustment.
      const minimum = data.waiveAdditional ? 0 : data.g.mod('additionalPlayCost', data.p)
      const quote = parts ? quotePrice(x, parts, minimum) : quotePrice(Math.max(0, x + adjustment), [])
      return data.g.payOperation(data, quote, x)
    })
  private static readonly chooseVariableCost = ask({ choose: 'variable-cost' },
    ({ g, p, adjustment, parts, waiveAdditional }: VariableCost) => {
      const { max, prompt, purpose, suggested } = def(p).variableCost!(g, p, adjustment, waiveAdditional)
      const minimum = waiveAdditional ? 0 : g.mod('additionalPlayCost', p)
      const offers = amounts(max).map(o => ({
        ...o, amountOffer: {
          value: o.mode,
          preferred: o.mode === suggested,
          pay: parts ? quotePrice(o.mode, parts, minimum).paid : Math.max(0, o.mode + adjustment),
        },
      }))
      return g.choose(p.owner, prompt, offers, undefined, purpose)
    }, Match.variableAmount)
  private *payOperation(data: Operation & { origin: string }, price: Price, x?: number): Flow {
    // CR 8.6.7a–c. The incoming card has left the hand but is still
    // inactive when resolving reactions to the entire play cost.
    const { p } = data
    this.move(p, 'other')
    p.marks.playing = 1
    const fund = this.fund(p.owner, price.paid, { purpose: 'play', target: p })
    return yield* Match.playResolution.resolve({ ...data, price, x, playing: 'credits' }, fund)
  }
  private static readonly playResolution = mechanic('play', function* (progress: PlayResolution): Flow {
    switch (progress.playing) {
      case 'credits': {
        const { playing: _, x, ...data } = progress
        const { g, p } = data
        if (x !== undefined) p.marks.x = x
        const extra = !data.waiveAdditional && def(p).payExtra
        if (extra) return yield* Match.playResolution.resolve({ ...data, playing: 'additional-cost' }, g.attributed(p, () => extra(g, p)))
        return yield* g.finishOperationCost(data)
      }
      case 'additional-cost': {
        const { playing: _, ...data } = progress
        return yield* data.g.finishOperationCost(data)
      }
      case 'payment': {
        return yield* progress.g.announceOperation(progress)
      }
      case 'unblanked': {
        const { g, p } = progress
        return yield* Match.playResolution.resolve({ ...progress, playing: 'played' }, g.emit('played', p))
      }
      case 'played': {
        const { playing: _, ...data } = progress
        const { g, p } = data
        return yield* Match.playResolution.resolve({ ...data, playing: 'ability' }, g.attributed(p, () => (def(p).play ?? noop)(g, p)))
      }
      case 'ability': {
        const { g, p, removeAfter } = progress
        if (p.marks.untilEndOfTurn) g.delayed.push(p.snapshot())
        if (p.zone === 'other' && p.marks.resolving && !sub(p, 'lockdown') && !sub(p, 'current')) {
          if (removeAfter || def(p).removeAfterPlay) g.removeFromGame(p)
          else return yield* Match.playResolution.resolve({ g, p, playing: 'discard' }, g.trashMany([p], 'game'))
        }
        return yield* g.finishOperation(p)
      }
      case 'discard': {
        const { g, p } = progress
        return yield* g.finishOperation(p)
      }
      case 'play': {
        const { g, p } = progress
        if (p.card.type === 'operation') {
          if (g.timingVersion < 11) g.flags.lastOperation = g.flags.actions || 0
          else g.flags.operationWindow = g.windowDepth + 1
        }
        if (sub(p, 'terminal') && p.owner === g.active && g.flags.actionPhase !== 0) {
          g.flags.terminal = 1
          g.changeClicks(p.owner, -g[p.owner].clicks, p)
        }
        return
      }
    }
  }, (child, state) =>
    state.playing === 'ability' || state.playing === 'additional-cost' ? child.ability :
    state.playing === 'credits' ? child.pays(state.p.owner, state.p, state.price?.paid, 'play') :
    state.playing === 'discard' ? child.trash : child.event === state.playing)

  private *finishOperationCost(data: QuotedPlay): Flow {
    return yield* Match.playResolution.resolve({ ...data, playing: 'payment' }, this.payments.finishPlayCost(this))
  }

  private expireCurrent(side: Side) {
    const current = this[side].other.find(p => p.marks.resolving && sub(p, 'current'))
    if (current?.marks.removeOnExpiry) this.removeFromGame(current)
    else if (current) this.move(current, 'discard')
    // Restore the Corp identity's remote limit before resolving score or
    // play triggers. Older matches already have their next decision pinned.
    return this.timingVersion >= 11 && side === 'runner' && !!current && !!def(current).blanksOpponent
      && !!def(this.corp.identity).on?.unblanked
  }

  private *announceOperation({ p, origin, removeAfter, price }: QuotedPlay): Flow {
    const d = def(p)
    let unblanked = false
    if (sub(p, 'current')) {
      this.expireCurrent('corp')
      unblanked = this.expireCurrent('runner') && !(p.owner === 'runner' && d.blanksOpponent)
      if (removeAfter) p.marks.removeOnExpiry = 1
    }
    p.marks.resolving = 1
    if (d.blanksIdentities) this.flags.blank = 1
    if (origin !== 'hand') p.marks.replay = 1
    if (sub(p, 'mandate')) this.flags.mandates = 1 + (this.flags.mandates || 0)
    const clickCost = this.takeCardClicks(p)
    const grantedBy = this.effectSource !== p ? this.effectAction : undefined
    p.playAction = this.cardAction(p, 'play')
    const entry = this.report({ kind: 'play', action: p.playAction, ...(grantedBy && { grantedBy }), side: p.owner, id: p.id, uid: p.uid, zone: origin, ...(clickCost && { clickCost }) },
      L.lower(L.line(p.owner, 'other', L.plays(p.owner, L.card(p)), ...this.attribution(p))))
    if (price) recordPrice(this, entry, price)
    this.resources.claim(entry, 'play', p)
    p.playEntry = entry
    this.resources.anchor(p, 'play', entry)
    if (sub(p, 'double')) this.flags.double = 1
    this.flags['played:' + p.card.type] = (this.flags['played:' + p.card.type] || 0) + 1
    if (unblanked)
      return yield* Match.playResolution.resolve({ g: this, p, removeAfter, playing: 'unblanked' }, this.emit('unblanked'))
    return yield* Match.playResolution.resolve({ g: this, p, removeAfter, playing: 'played' }, this.emit('played', p))
  }

  private *finishOperation(p: Piece): Flow {
    return yield* Match.playResolution.resolve({ g: this, p, playing: 'play' }, this.emit('play', p))
  }

  private basics(side: Side) {
    return basics(this, side, this.delayed)
  }
  private clickActions(side: Side) {
    const clicksOnly = this[side].clicks ? cardAbilities(this, side, clickWindow) : []
    const all = [...this.basics(side), ...clicksOnly].filter(
      o => !this.distinctAction || !repeatRestriction(this, actionKind(o)),
    )
    if (side === 'runner' && !this.flags.acted && this.mod('runFirstAction')) {
      const runs = all.filter(o => o.kind === 'run' || o.kind === 'play' &&
        this.runner.hand.some(p => p.uid === o.card && sub(p, 'run')))
      if (runs.length) return runs
    }
    return all
  }
  // Quote the menu after two ordinary passes. A rez, score or other
  // paid play belongs in the current window and cannot be queued here.
  private nextClicks(side: Side) {
    const d = this.current
    if (this.winner || this.run || this.distinctAction || this.responseRequest ||
        side !== this.active || d.side !== side || d.window !== 'response' || d.priority !== 'first') return
    return this.clickActions(side)
  }
  private clickQuote(side: Side, o: Option, stringify = stableJSON) {
    // The check includes the install quote, available hosts, targets and
    // discard count. Ignore labels and wire order across a server restart.
    const id = pricedChoice({ side, phase: 'action', options: [] }, o)
    if (this.wire && stringify === stableJSON)
      return createHash('sha256').update(stableJSON([id, wireTerms(o)])).digest('base64url')
    return createHash('sha256').update(stringify([
      id, o.serverInstall, o.runTargets, o.iceHosts, o.rigHosts, o.discardCount, o.replaces, o.installCost,
    ])).digest('base64url')
  }
  private clickKey(side: Side, o: Option) {
    const quote = this.clickQuote(side, o)
    return 'next/' + this.wireGeneration + '.' + (this.signChoice('next', quote) ?? quote)
  }
  private checkClickPlan(d: Decision, option: Option, plan: MovePlan) {
    if (plan.reviewPrograms !== undefined) validateProgramReview(option, plan.reviewPrograms)
    if (plan.discards) validateDiscards(d, option, this[d.side].hand, plan.discards)
    if (plan.trashInstalled) planServerInstall(this, d, option, plan.trashInstalled)
  }
  validateNextClick(side: Side, key: string, plan: MovePlan) {
    const options = this.nextClicks(side)
    const matches = options?.filter(o => this.clickKey(side, o) === key)
    if (!options || matches?.length !== 1) throw new InvalidPick('The action offer changed')
    this.checkClickPlan({ side, phase: 'action', options }, matches[0], plan)
    return this.clickQuote(side, matches[0])
  }
  afterClickPass(side: Side, quote: string, plan: MovePlan) {
    const d = this.current
    if (this.responsePlayed || this.winner || this.run || this.active !== side) return
    if (d.side !== side && d.window === 'response' && d.priority === 'last') return 'waiting'
    if (d.side !== side || d.phase !== 'action' || d.window || this.distinctAction) return
    let matches = d.options.filter(o => this.clickQuote(side, o) === quote)
    // Only an already queued click may carry a pre-sorting quote.
    if (!matches.length) matches = d.options.filter(o => this.clickQuote(side, o, JSON.stringify) === quote ||
      this.clickQuote(side, o, value => stableJSON(value)) === quote)
    if (matches.length !== 1) return
    try {
      this.checkClickPlan(d, matches[0], plan)
    } catch (error) {
      // Restoring a stale selection must never reject the other seat's pass.
      if (error instanceof InvalidDiscard || error instanceof InvalidInstall) return
      throw error
    }
    const index = d.options.indexOf(matches[0])
    return this.wireKey(index)
  }
  // A combined menu is the offer of a click after two prospective passes.
  // A separate action-only menu means both passes have already happened.
  private responseOptions(side: Side) {
    const d = this.current
    if (this.winner || this.run || this.distinctAction || this.responseRequest ||
        side === this.active || d.side !== this.active || d.phase !== 'action' || d.window !== 'response') return
    const options = cardAbilities(this, side, responseWindow)
    addExpiringPumps(this, side, options)
    return options
  }
  private responseChoice(side: Side, option: Option) {
    return queuedChoice({ side, phase: 'response', window: 'response', options: [] }, option, this.legacyChoices)
  }
  private preparation(side: Side) {
    if (!this.responseRequest && !this.distinctAction)
      return prepareResponse(this, this.current, side, this.wireGeneration, this.prepared?.side === side ? this.prepared : undefined)
  }
  // Stored, uncommitted preferences predate signed buttons. Translate
  // only an exact quote at the same generation. This reader is never used
  // to accept a submitted move or to carry a plan across a rewind.
  refreshLegacyPreparation({ side, settings }: PendingTiming) {
    const key = settings.prepared
    if (!this.wire?.legacy || !key?.startsWith('prepare/' + this.generation + '.')) return
    const plans = this.preparation(side)?.plans
    if (!plans || plans.has(key)) return
    const digest = key.slice(key.indexOf('.') + 1)
    const matches = [...plans].filter(([, plan]) =>
      createHash('sha256').update(JSON.stringify(plan)).digest('base64url') === digest)
    if (matches.length === 1) settings.prepared = matches[0][0]
  }
  private responseKey(side: Side, option: Option) {
    // Bind the original copy, mode, target and price to this decision.
    const identity = this.responseChoice(side, option)
    const hash = this.signChoice('respond', [identity, wireTerms(option)]) ??
      createHash('sha256').update(identity).digest('base64url')
    return 'respond/' + (this.wire ? this.wireGeneration : this.generation) + '.' + hash
  }
  get reviewProgramInstalls() {
    return alwaysReviewPrograms({ manualWindows: this.manualWindows.runner, stops: this.policies.runner })
  }
  reviewPayments(side: Side) {
    return (this.timingVersion >= 9 && this.manualWindows[side]) ||
      timingMode({ stops: this.policies[side], manualFunding: this.manualFunding[side] }, 'payment') === 'always'
  }
  private policy(side: Side, id: Stop) {
    return this.manualTiming(side) ? 'always' : this.policies[side][id] ?? 'smart'
  }
  private canKeepTurnPass(d: Decision) {
    return d.window === 'start-window' && this.policy(d.side, d.window) === 'smart' &&
      !!priorityStop(this, d.side, 'smart', d.window, priorityOptions(d).filter(o => o.kind !== 'continue'), false)
  }
  private approachShortcut() {
    const d = this.current, side = d.side
    if (!this.run || this.holds[side] || (side === 'runner' && this.run.position > 1 &&
        this.policy(side, 'inward') !== 'smart')) return
    const quote = approachPass(this, d)
    if (quote && this.policy(side, quote.window) === 'smart') return quote
  }
  private passApproach(side: Side) {
    const d = this.current
    const pass = d.options.findIndex(a => a.kind === 'continue')
    if (d.side !== side || (d.window !== 'approach-ice' && d.window !== 'approach-server') || pass < 0)
      throw new InvalidPick('Missing approach pass')
    this.next(pass)
  }
  private rememberPass(side: Side, phase: string, options: Option[]) {
    if (phase === 'end-window' && side === 'runner' && this.active === side) {
      const prior = passAfterDiscard(this, options)
      if (prior) this.responsePass = prior
      const pass = passAfterDiscard(this, options, true)
      if (pass && pass.key !== prior?.key && !this.activeCards('runner').some(p => def(p).installCostResets?.(this, p)))
        this.responsePass = pass
    } else if (phase === 'start-window' && side === 'runner' && this.active === 'corp') {
      const key = responseKey(this, side, options)
      if (key)
        this.responsePass = { key, context: discardContext(this, true) }
    } else if (phase === 'start-window' && side === 'corp' && this.active === 'runner') {
      const pass = passAtRunnerStart(this, options)
      // Even a trigger that leaves the board unchanged can interrupt this pass.
      if (pass)
        this.responsePass = { ...pass, generation: this.generation }
    } else if (phase === 'response' && side !== this.active) {
      this.responsePass = responseKey(this, side, options)
    }
  }
  private splitActionWindow() {
    const side = isolatedSeat(this) ?? this.active
    const opponent = other(side)
    const mode = this.policy(opponent, 'response')
    const carry = typeof this.responsePass !== 'string' ? this.responsePass : undefined
    this.responsePass = typeof this.responsePass === 'string' ? this.responsePass : this.responsePass.key
    if (this.current?.side === side && privateTiming(this, opponent, mode, 'response')) this.disclose()
    const options = mode === 'smart'
      ? cardAbilities(this, opponent, { ...responseWindow, rez: !this[side].clicks || beforeVirusCashOut(this) }) : undefined
    const inactive = options ? responseKey(this, opponent, options) : ''
    if (side === 'runner' && samePurge(this, this.responsePass, inactive)) this.responsePass = inactive
    if (inactive !== this.responsePass || (!!inactive && !!options && (
      (carry && ((carry.generation !== undefined && carry.generation !== this.generation) ||
        changedBeforeAction(this, carry.context, options))) ||
      (!!this.responseBaseline && this.riskChanged(this.responseBaseline, options))
    ))) this.responsePass = ''
    return (
      this.policy(side, 'response') !== 'smart' ||
      mode === 'always' ||
      mode === 'able' ||
      (!!inactive && !this.responsePass)
    )
  }
  window(window: 'response'): Flow<'combine' | undefined>
  window(window: Stop, offer?: IceOffer): Flow
  *window(window: Stop, offer?: IceOffer): Flow<'combine' | void> {
    const r = this.run
    // Only the inward window may separate a movement decision from
    // the requested approach. Never follow a redirect or nested encounter.
    if (this.prepared && (this.windowDepth || r?.ended || r?.flags.redirected ||
        (this.prepared.window !== window && !(window === 'inward' && this.prepared.window === 'approach-ice'))))
      this.prepared = undefined
    if (
      r?.ended ||
      r?.flags.redirected ||
      (window === 'encounter-ice' && (r?.flags.bypass || !r?.ice?.rezzed))
    )
      return
    this.upgradeTimingAt('window')
    if (this.objective && r && window === 'approach-ice') {
      this.flags.puzzleApproach = (this.flags.puzzleApproach ?? 0) + 1
      r.flags.puzzleApproach = this.flags.puzzleApproach
    }
    this.windowDepth++
    const state: PriorityWindow = {
      g: this, window, offer,
      requested: window === 'response' && !!this.responseRequest,
      // A separate paid window keeps the Runner's earlier pass until
      // someone plays an ability.
      runnerPassed: window === 'response' && this.active === 'corp' && !!this.responsePass,
      untouched: true, side: this.active, passes: 0,
    }
    return yield* this.priority(state)
  }

  restoreActivities({ active, choice }: Position) {
    this.enterAction()
    this.windowDepth = active.filter(a => 'mechanic' in a.owner && a.owner.mechanic === 'priority').length +
      Number(choice.choose === 'paid-ability')
  }

  private closeWindow({ window }: PriorityWindow, result?: 'combine') {
    if (this.flags.hqWindow && !this.run) delete this.flags.hqWindow
    if (this.flags.damageWindow === this.windowDepth) delete this.flags.damageWindow
    else if (this.flags.damageWindow > this.windowDepth) this.flags.damageWindow--
    if (this.flags.operationWindow === this.windowDepth && result !== 'combine') delete this.flags.operationWindow
    else if (this.flags.operationWindow > this.windowDepth) this.flags.operationWindow--
    this.windowDepth--
    if (this.prepared?.window === window) this.prepared = undefined
    this.check()
    if (result === 'combine') publish({ kind: 'combined-window' })
    return result
  }

  private *priority(state: PriorityWindow): Flow<'combine' | undefined> {
    if (this.run?.ended || this.run?.flags.redirectEncounter) return this.closeWindow(state)
    if (this.payments.pending)
      return yield* Match.priorityResolution.resolve({ state, run: this.run, interrupt: 'payment' }, this.payments.settle(this))
    if (this.rig.some(p => p.faceup && (p.host && def(p).when?.weakHost?.(this, p) || staticCondition(this, p))))
      return yield* Match.priorityResolution.resolve({ ...state, interrupt: 'weakHost' }, this.emit('weakHost'))
    return yield* this.offerPriority(state, this.run)
  }

  private static readonly priorityResolution = mechanic('priority', function* (progress: PriorityResolution): Flow<'combine' | undefined> {
    switch (progress.interrupt) {
      case 'payment': {
        const { state, run } = progress
        return yield* state.g.offerPriority(state, run)
      }
      case 'fullBreak': case 'weakHost': {
        const { interrupt: _, ...state } = progress
        return yield* state.g.priority(state)
      }
      case 'paid-ability': case 'score': case 'rez': case 'break': case 'planned-break': case 'pump': case 'stealth': {
        const { state, hardware } = progress
        if (hardware && state.g.run)
          return yield* Match.priorityResolution.resolve({ ...state, interrupt: 'usedHardware' }, state.g.emit('usedHardware'))
        return yield* state.g.checkPriorityRun(state)
      }
      case 'usedHardware': {
        const { interrupt: _, ...state } = progress
        return yield* state.g.checkPriorityRun(state)
      }
      case 'end-run': {
        const { interrupt: _, ...state } = progress
        state.g.check()
        state.passes = 0
        return yield* state.g.priority(state)
      }
    }
  }, (child, state) => {
    if ('state' in state && state.interrupt !== 'payment')
      return !!state.hardware === (child.source?.card.type === 'hardware') &&
        checkActivation(child, state.state.side, state.interrupt)
    return state.interrupt === 'end-run' ? child.mechanic === 'run-interrupt' : child.event === state.interrupt
  }, (progress) => {
    if (progress.interrupt === 'planned-break') progress.state.g.declinedDuringBreak = undefined
  })

  private *offerPriority(state: PriorityWindow, r?: Run): Flow<'combine' | undefined> {
    const { window } = state
    // Both movement windows count as movement for card abilities.
    const phase = priorityPhase(window)
    // The original window completes after a change of position, but the
    // old ice can no longer be rezzed or broken (6.1.2d, 8.5.10).
    const displaced = r && (r.flags.redirected ||
      (phase === 'encounter-ice' && (r.flags.bypass || !r.ice?.rezzed)) ||
      (phase === 'approach-ice' && r.ice?.zone !== 'installed'))
    if (displaced) r.phase = 'movement'
    if (r && !displaced && phase === 'encounter-ice') {
      refreshSubs(this)
      // CR 6.5.7 also covers entering with no subroutines or losing
      // the last unbroken one to Hush.
      if (!r.boosts.fullyBroken && r.subs.every(s => s.broken)) {
        r.boosts.fullyBroken = 1
        const source = r.subs[0]?.by
        return yield* Match.priorityResolution.resolve({ ...state, interrupt: 'fullBreak' }, this.emit('fullBreak', r.subs.every(s => s.by === source) ? source : undefined))
      }
    }
    const play = this.priorityStep(state, !!displaced)
    if (play === 'combine') return this.closeWindow(state, 'combine')
    if (play && !('resolve' in play)) return yield* Match.priorityQuestion(play)
    return yield* this.resolvePriority(state, play)
  }

  private static readonly priorityChoice = reply(
    (menu: PriorityMenu, { decision, index }: MenuAnswer) => {
      const { state } = menu
      const play = state.g.takePriority(menu, decision, decision.options[index], state.offer)
      return state.g.resolvePriority(state, play)
    })
  private static readonly priorityQuestion = domainQuestion({ choose: 'paid-ability' },
    (menu: PriorityMenu) => menu.state.g.priorityMenu(menu), Match.priorityChoice, true)

  private *resolvePriority(state: PriorityWindow, play?: PriorityPlay): Flow<'combine' | undefined> {
    if (!play) {
      if (state.passes) return this.closeWindow(state)
      state.passes = 1
      state.side = other(state.side)
      return yield* this.priority(state)
    }
    state.runnerPassed = state.untouched = false
    if (state.offer) state.offer.declined = undefined
    if (play.origin === 'planned-break') this.declinedDuringBreak = new Set()
    return yield* Match.priorityResolution.resolve({ state, hardware: play.hardware, interrupt: play.origin }, play.resolve)
  }

  private *checkPriorityRun(state: PriorityWindow): Flow<'combine' | undefined> {
    return yield* Match.priorityResolution.resolve({ ...state, interrupt: 'end-run' }, this.resolveEndRun())
  }

  // Resolve Smart timing and automatic responses exactly once. A stopped
  // window carries the reason for stopping, never the candidate abilities.
  private priorityStep(state: PriorityWindow, displaced: boolean): PriorityMenu | PriorityPlay | 'combine' | undefined {
    const { side, window, passes, runnerPassed, untouched, requested, offer } = state
    const r = this.run
    const phase = priorityPhase(window)
    const mode = this.policy(side, window)
    const plan = this.prepared?.side === side && this.prepared.window === window ? this.prepared : undefined
    if (plan) this.prepared = undefined
    const triggered = plan?.when !== 'rez' || (r?.ice?.rezzed && r.ice.uid === plan.ice)
    const ready = mode === 'smart' && !displaced && triggered ? plan : undefined
    // The responder acted and has now passed back. The active seat can
    // take its last paid play or spend a click in the same menu. A
    // separate pass here could also give away an unrezzed asset.
    if (window === 'response' && side === this.active && passes === 1 && mode === 'smart' && !ready)
      return 'combine'
    const options = windowAbilities(this, side, window, mode === 'always' || mode === 'able', displaced)
    // Plays in this window, preparations, and timing overrides take
    // precedence this time. None revoke consent for a later matching start.
    const saved = window === 'start-window' && this.turnPasses?.[side]?.[this.active]
    const kept = saved && untouched && mode === 'smart' && !plan &&
      !!priorityStop(this, side, mode, window, options, displaced) &&
      coversTurnPass(saved, this, side, options, this.stackInfo.changes)
    const afterOpponent = side === this.active && passes === 1
    const request = window === 'response' && this.responseRequest?.side === side ? this.responseRequest : undefined
    const reason = () => this.holds[side] || request || ready ? { reason: 'held' as const }
      // An automatic split is just as observable as an explicit request.
      : window === 'response' && side === this.active && side === 'corp' && mode === 'smart' && hiddenRoot(this)
        ? { reason: 'board' as const }
      : runnerPassed && side === 'runner' && mode === 'smart' ? undefined
      : window === 'start-window' && side === 'runner' && this.active === 'corp' && mode === 'smart' &&
        typeof this.responsePass !== 'string' && passedInstallBeforeTurn(this, this.responsePass, options) ? undefined
      : priorityStop(this, side, mode, window, options, displaced, afterOpponent, offer)
    // On the combined menu both seats can act. If Respond arrives first,
    // Smart counts the active seat's first pass here. A hold still wins.
    const combined = requested && side === this.active && this.current.phase === 'action' && mode === 'smart'
    const stop = kept || combined ? undefined : reason()
    if (kept) {
      this.disclose()
      this.rememberPass(side, phase, options)
    }
    const actor = this.current?.side
    if (actor && actor !== side && !displaced && (!stop || mode === 'able') &&
        privateTiming(this, side, mode, window)) this.disclose()
    // Offer 6.9.4c early instead of silently passing 6.9.4b. Offer it
    // even with an empty grip so the Corp can't infer hidden abilities.
    // A held or explicitly requested priority window still gets its own pass.
    if (this.combinedMovement && r && !r.flags.vanished && !displaced && window === 'movement' && side === 'runner' && mode === 'smart' &&
        (!stop || (this.priorityIntent?.window === 'movement' && stop.reason !== 'held'))) {
      if (this.priorityIntent?.window !== 'movement') openMovement(this)
      return { state, movement: true, allPumps: true }
    }
    const preview = window === 'approach-server' && this.openWindowOptions ||
      precedesIce(window) && this.publicQuestions ||
      (window === 'start-window' || window === 'end-window') && this.turnWindowOptions
    const question = preview && !kept && !displaced && mode === 'smart' && stop?.reason !== 'held'
      ? earlyQuestion(this, this.delayed, side, window, !!stop, state.offered) : undefined
    if (question && this.turnWindowOptions) state.offered = question.source
    if (!stop && !question) return
    // Undo must look the same for a manual bluff and an unseen rez.
    // Keep it available if the public board already warrants the stop.
    if (actor && actor !== side) {
      const bluff = (mode === 'always' || !!ready) && !displaced && privateTiming(this, side, mode, window)
      if (bluff || stop?.reason === 'ability' || stop?.reason === 'able') {
        const visible = options.filter(a => !a[sourcePiece] || isVisible(actor, a[sourcePiece]))
        if ((bluff || visible.length !== options.length) &&
            !priorityStop(this, side, bluff ? 'smart' : mode, window, visible, displaced, afterOpponent, offer))
          this.disclose()
      }
    }
    this.holds[side] = false
    const context: PriorityMenu = {
      state, ...(question && { trigger: question }), displaced: displaced || undefined, allPumps: mode === 'always' || mode === 'able' || undefined,
      pause: (r || question) && stop ? {
        reason: stop.reason,
        ability: stop.option && paidAbility(stop.option),
      } : undefined,
    }
    if (!request && (!ready || ready.choice === 'ask')) return context
    const decision = this.priorityMenu(context, options)
    // A direct response survives an uninterrupted pass by the active
    // player. Never guess if the requested action changed or disappeared.
    const selected = request?.choice
      ? options.filter(a => this.responseChoice(side, a) === request.choice) : []
    if (request) {
      this.responseRequest = undefined
      this.disclose()
    }
    let use = selected.length === 1 ? selected[0] : undefined
    if (ready && ready.choice !== 'ask' && quoteWindow(this, decision) === ready.quote) {
      const matches = options.filter(a => ready.choice === 'pass' ? a.kind === 'continue' :
        queuedChoice(decision, a, this.legacyChoices) === ready.choice)
      if (matches.length === 1) {
        use = matches[0]
        this.disclose()
      }
    }
    if (!use) return context
    return this.takePriority(context, decision, use, offer)
  }
  private priorityMenu(context: PriorityMenu, existing?: Option[]): Decision {
    const { state: { side, window, passes }, displaced, allPumps, pause } = context
    const r = this.run
    const phase = priorityPhase(window)
    const cardWindow = priorityCardWindow(this, window, displaced)
    const options = existing ?? windowAbilities(this, side, window, !!allPumps, !!displaced)
    if (!allPumps && (displaced || window !== 'encounter-ice')) addExpiringPumps(this, side, options)
    if (context.movement)
      return { side, phase, cardWindow, options: [...movementOptions(this), ...options] }
    options.push(
      action(
        'continue',
        msg(displaced
          ? 'Pass priority'
          : side === 'runner' && phase === 'encounter-ice'
          ? r?.subs.some((s) => !s.broken && !s.fired)
            ? 'Resolve remaining subroutines'
            : 'Continue past ice'
          : side === 'corp' && phase === 'approach-ice' && !r?.ice?.rezzed
          ? 'Leave unrezzed'
          : 'Pass priority'),
      ),
    )
    const ice = !displaced && window === 'approach-ice' && side === 'corp' ? r?.ice : undefined
    const pickHint = ice && !ice.rezzed && !options.some(a => a.kind === 'rez' && a.card === ice.uid)
      ? rezShortfallHint(this, ice) : undefined
    const decision: Decision = { side, phase, cardWindow, options, window, priority: passes ? 'last' : 'first', ...hintFields(pickHint) }
    if (pause) decision.pause = {
      reason: pause.reason,
      option: pause.ability && options.find(a => samePaidAbility(pause.ability!, a)),
    }
    const question = context.trigger ?? context.approach
    return question ? withEarlyQuestion(this, decision, question) : decision
  }
  private takePriority(context: PriorityMenu, decision: Decision, o: Option, offer?: IceOffer): PriorityPlay | undefined {
    const { state: { side, window }, displaced } = context
    const options = priorityOptions(decision)
    const r = this.run
    if (context.movement && (o.kind === 'continue' || o.kind === 'jack-out')) {
      queueMovement(this, o.kind)
      recordRunPass(this, window, options)
      return
    }
    if (o.earlyAnswer) {
      if (this.publicPicks && context.trigger?.unavailable) {
        // The trigger has no question to consume a decline. Record a pass.
        clearIntent(this, window)
        deferredChoices.add(this)
      } else queueEarlyAnswer(this, decision, o)
    }
    if (o.exec) interruptIntent(this, window, side, o)
    const passing = o.kind === 'continue' || o.earlyAnswer
    if (r && passing) recordRunPass(this, displaced ? 'movement' : window, options)
    if (offer && side === 'corp' && o.kind === 'continue' && precedesIce(window)) {
      offer.ice = nextIce(this)
      // Compare the same offer across phases without changing recorded choices.
      if (offer.ice?.rezzed) offer.declined = options.filter(o => o.kind !== 'continue').map(paidAbility)
    }
    if (passing && !r && (window === 'end-window' || window === 'start-window' || window === 'response'))
      this.rememberPass(side, window, options.filter(action => action.kind !== 'continue'))
    else if (window === 'response' && side !== this.active) this.responsePass = ''
    if (!o.exec) return
    this.upgradeTimingAt('play', true)
    if (window === 'response') this.responsePlayed = true
    // Preserve the chance to respond after the active player acts,
    // but never play the queued card against a changed board.
    if (window === 'response' && this.responseRequest) delete this.responseRequest.choice
    const program = o[sourcePiece] ?? this.rig.find(p => p.uid === o.card)
    if (this.run && program) def(program).programUse?.used(this, program)
    if (this.run?.source && def(this.run.source).tracksProgramUse && program?.card.type === 'program')
      this.run.flags['used:' + program.uid] = 1
    const exec = this.selectedBreak ?? o.exec
    const quick = !!this.selectedBreak || o.dynamic === 'auto-pump-and-break'
    this.selectedBreak = undefined
    return {
      resolve: this.controlled(side, exec, o[sourcePiece] ?? this.rig.find(p => p.uid === o.card)),
      origin: priorityOrigin(o, quick),
      hardware: o.id && cards[o.id]?.type === 'hardware' ? true : undefined,
    }
  }
  private *opening(setup?: MissionSetup): Flow {
    return yield* this.dealHand('corp', setup)
  }
  private *dealHand(side: Side, setup?: MissionSetup): Flow {
    this.shuffle(side, 'opening')
    if (setup) this.installs.lastRemote = Math.max(this.installs.lastRemote, prepare(this, side, setup))
    if (this.observes('openingStack', this[side].identity))
      return yield* Match.openingResolution.resolve({ g: this, side, setup, deal: 'openingStack' }, this.emit('openingStack', this[side].identity))
    return yield* this.startingHand(side, setup)
  }
  private *startingHand(side: Side, setup?: MissionSetup): Flow {
    return yield* Match.openingResolution.resolve({ g: this, side, setup, deal: 'hand' }, this.draw(side, 5 + this.mod('openingHand', undefined, side)))
  }
  private static readonly openingResolution = mechanic('opening', function* (progress: OpeningResolution): Flow {
    switch (progress.deal) {
      case 'openingStack': return yield* progress.g.startingHand(progress.side, progress.setup)
      case 'hand': {
        const { g, side, setup } = progress
        if (side === 'corp') return yield* g.dealHand('runner', setup)
        if (g.heist && setup?.systemCards)
          g.heist.placeSystems(g, setup.systemCards, (id, owner) => g.makePiece(id, owner, 'installed'))
        const fixed = setup?.runner?.keepPreset ? setup.runner.hand?.length ?? 0 : 0
        if (g.heist && g.heist.job !== 'hq') {
          // Raids skip the Corp's opening. The Runner can redraw only the
          // random portion of their hand, keeping the marked cards in place.
          g.heist.beginRaid(g)
          g.active = 'runner'
          g.turn = 1
          g.serial = 1
          if (fixed) return yield* Match.keepHand({ g, side: 'runner', fixed })
          return yield* g.startTurn()
        }
        return yield* Match.keepHand({ g, side: 'corp', fixed: fixed || undefined })
      }
      case 'mulligan': {
        const { deal: _, ...data } = progress
        return yield* data.g.finishMulligan(data)
      }
      case 'setup': {
        const { g } = progress
        return yield* g.startTurn()
      }
    }
  }, (child, state) => state.deal === 'setup' || state.deal === 'openingStack' ? child.event === state.deal : child.draw)
  private static readonly redraw = reply(function* (data: Mulligan, option: Option): Flow {
    const { g, side, fixed } = data
    if (option.kind === 'keep') {
      g.log(L.lower(L.line(side, 'other', L.msg(side === 'corp' ? 'Corp keeps their hand' : 'Runner keeps their hand'))))
      return yield* g.finishMulligan(data)
    }
    g.report({ kind: 'mulligan', side }, L.lower(L.line(side, 'other', L.msg(side === 'corp' ? 'Corp takes a mulligan' : 'Runner takes a mulligan'))))
    const held = side === 'runner' ? fixed ?? 0 : 0
    for (const p of g[side].hand.slice(held)) g.move(p, 'deck')
    g.shuffle(side, 'opening')
    return yield* Match.openingResolution.resolve({ ...data, deal: 'mulligan' }, g.draw(side, 5 + g.mod('openingHand', undefined, side) - held))
  })
  private static readonly keepHand = domainQuestion({ choose: 'mulligan' }, ({ g, side, fixed }: Mulligan): Decision => {
    const size = 5 + g.mod('openingHand', undefined, side)
    const held = side === 'runner' ? fixed ?? 0 : 0
    return {
      side,
      phase: 'mulligan',
      ...promptFields(size !== 5 ? joinMessages([msg('Keep hand'), msg('Redraw {0}', size - held)]) : held ? msg('Keep all five or redraw three? The two marked cards stay.') : msg('Keep these five cards or redraw once?')),
      options: [action('keep', msg('Keep hand')), action('mulligan', held ? msg('Redraw {0}', size - held) : msg('Redraw hand'))],
    }
  }, Match.redraw)

  private *finishMulligan({ side, fixed }: Mulligan): Flow {
    if (side === 'corp') return yield* Match.keepHand({ g: this, side: 'runner', fixed })
    if (this.heist && this.heist.job !== 'hq') return yield* this.startTurn()
    return yield* Match.openingResolution.resolve({ g: this, deal: 'setup' }, this.emit('setup'))
  }

  // Direct phase entry supports isolated positions. Live matches progress
  // at each phase boundary without saving the rest of the turn as work.
  beginTurn(side: Side, pl: PlayerState) { return isolatedPhase(this, side, this.startTurn(side, pl)) }
  actionPhase(side: Side, _pl: PlayerState) { return isolatedPhase(this, side, this.playActions(side)) }
  endTurn(side: Side, _pl: PlayerState) { return isolatedPhase(this, side, this.discardPhase(side)) }

  private *startTurn(side = this.active, pl = this[side]): Flow {
    this.serial++
    this.transcript.archivesRevealed = undefined
    if (side === 'runner') delete this.runner.identity.marks.preventDamage
    if (side === 'corp') this.turn++
    const prev = this.flags
    this.flags = Object.assign(bag(), {
      lastSuccess: prev.success ?? 0,
      ...(prev.accessed && { lastAccess: 1 }),
      lastHQ: prev['success:hq'] ?? 0,
      lastSteal: prev.steal ?? 0,
      lastTrash: prev.runnerTrash ?? 0,
      ...(prev.trashedDuringAccess && { lastAccessTrash: 1 }),
    })
    if (side === 'runner') {
      if (prev.additionalRunnerTurns > 1) this.flags.additionalRunnerTurns = prev.additionalRunnerTurns - 1
      if (prev.additionalRunnerTurns ? prev.corpLastScore : prev.score && this.deckIncludes('runner', d => !!d.remembersScore))
        this.flags.corpLastScore = 1
    }
    // Penalties through the next Runner discard and until the next Runner
    // turn expire at opposite turn boundaries, independent of identity changes.
    if (side === 'runner' && prev.handSizePenalty) this.flags.handSizePenalty = prev.handSizePenalty
    if (side === 'corp' && prev.handSizePenaltyUntilRunnerTurn)
      this.flags.handSizePenaltyUntilRunnerTurn = prev.handSizePenaltyUntilRunnerTurn
    if (side === 'corp' && (prev['install:resource'] || prev.stolenPoints) && this.deckIncludes('corp', d => !!d.remembersRunnerTurn)) {
      this.flags.lastResources = prev['install:resource'] || 0
      this.flags.lastStolenPoints = prev.stolenPoints || 0
    }
    if (side === 'corp' && prev.firstRunClickLost && this.deckIncludes('corp', d => !!d.tracksRunClickLoss))
      this.flags.lastRunClickLost = 1
    if (side === 'corp' && prev.runs && this.deckIncludes('corp', d => !!d.remembersRuns)) {
      this.flags.lastRuns = prev.runs
      if (prev.neutralRuns) this.flags.lastNeutralRuns = prev.neutralRuns
    }
    if (side === 'runner') for (const key of Object.keys(prev))
      if (key.startsWith('blockSubtype:')) this.flags[key] = prev[key]
    for (const site of this.servers) this.flags['lastSuccess:' + site.id] = prev['success:' + site.id] || 0
    if (side === 'corp' && prev.cannotAdvanceNext) this.flags.cannotAdvance = 1
    this.blockedIceSubtypes = undefined
    if (this.turnChoices) this.turnChoices = this.turnChoices.filter(t => t.through >= this.serial)
    this.distinctAction = undefined
    this.delayed = []
    if (side === 'corp')
      for (const p of pl.other.slice()) if (sub(p, 'lockdown') && p.marks.resolving) this.move(p, 'discard')
    this.report({ kind: 'turn', side, turn: this.turn }, L.turn(this.turn, side))
    pl.clicks = Math.max(
      0,
      (side === 'corp' ? 3 : 4) + this.mod('clicks', pl.identity, side) + this.mod('opposingClicks', pl.identity, other(side)) + (prev.nextClicks || 0),
    )
    this.flags.actionPhase = 0
    return yield* Match.turnStartResolution.resolve({ g: this, side, timing: 'start-window' }, this.window('start-window'))
  }
  private static readonly turnStartResolution = mechanic('turn-start', function* (progress: TurnStartResolution): Flow {
    switch (progress.timing) {
      case 'start-window': {
        const { g, side } = progress
        // The draw phase's first paid ability window precedes "turn begins".
        if (side === 'corp') for (const p of g.installed(side)) delete p.marks.lockUntilCorpTurn
        const identity = g[side].identity
        if (identity.marks.lostClicks) {
          g.changeClicks(side, -Math.min(g[side].clicks, identity.marks.lostClicks))
          delete identity.marks.lostClicks
        }
        for (const p of g.activeCards(side)) {
          if (p.marks.guestIdentity) continue // The host has the recurring credit ability.
          const refill = def(p).recurringAmount?.(g, p) ?? def(p).recurring
          if (refill != null) delete p.marks.spentRecurring
          if (refill) g.store(p, Math.max(0, refill - (p.counters.credit || 0)))
        }
        return yield* Match.turnStartResolution.resolve({ g, side, timing: 'turnStart' }, g.emit('turnStart'))
      }
      case 'turnStart': {
        clearIntent(progress.g, 'start-window')
        const { g, side } = progress
        if (side === 'corp') {
          if (isolatedSeat(g)) return yield* g.draw('corp', 1)
          return yield* Match.turnStartResolution.resolve({ g, timing: 'mandatory-draw' }, g.draw('corp', 1))
        }
        if (!isolatedSeat(g)) return yield* g.startActions()
        return
      }
      case 'mandatory-draw': {
        const { g } = progress
        if (g.observes('afterMandatoryDraw')) return yield* Match.turnStartResolution.resolve({ g, timing: 'afterMandatoryDraw' }, g.emit('afterMandatoryDraw'))
        return yield* g.startActions()
      }
      case 'afterMandatoryDraw': {
        return yield* progress.g.startActions()
      }
      case 'heist': {
        const { g } = progress
        return yield* g.playActions()
      }
    }
  }, (child, state) =>
    state.timing === 'heist' ? child.exit :
    state.timing === 'start-window' ? child.window(state.timing) :
    state.timing === 'mandatory-draw' ? child.draw :
    child.event === state.timing)

  private *match(setup?: MissionSetup, puzzle?: Puzzle | AnalysisPosition): Flow {
    if (!puzzle) return yield* this.opening(setup)
    this.installs.lastRemote = placePuzzle(this, 'position' in puzzle ? puzzle.position : puzzle)
    if ('position' in puzzle) puzzle.restore(this)
    else {
      openingFlags(this.flags, this.active, puzzle)
      // Earlier simultaneous trashes have batch IDs. Never reuse them.
      this.trashSerial = Math.max(this.flags.firstInstalledCorpTrash ?? 0,
        this.flags.firstFactionTrash ?? 0, this.flags.firstStackOrGripTrash ?? 0)
    }
    this.check()
    return yield* this.startActions()
  }

  private *startActions(): Flow {
    if (this.heist && this.active === 'runner')
      return yield* Match.turnStartResolution.resolve({ g: this, timing: 'heist' }, this.heist.offerExit(this))
    return yield* this.playActions()
  }

  private actionMenu(side: Side, combine: boolean, explicit: boolean): Decision {
    // Only combine windows while the other seat has preauthorized a pass.
    // Taking a paid option retains priority and rechecks the other seat.
    const options = this.clickActions(side)
    const paidActionWindow = combine && !this.distinctAction
    const priority = priorityCardWindow(this, 'response')
    if (paidActionWindow) {
      const paid = cardAbilities(this, side, priority)
      addExpiringPumps(this, side, paid)
      for (const option of paid) paidOptions.add(option)
      options.push(...paid)
    }
    const cardWindow = paidActionWindow ? { ...priority, phase: 'action' } : clickWindow
    const decision: Decision = { side, phase: 'action', options, cardWindow, window: explicit ? undefined : 'response' }
    if (paidActionWindow && this.cardPoolVersion < 5) distinguishCombinedModes(decision)
    // Both passes are already authorized here. An answer can finish the
    // action phase in the same step, before discards are calculated.
    if (this.turnWindowOptions && paidActionWindow && this[side].clicks === 0) {
      const early = earlyQuestion(this, this.delayed, side, 'response', false)
      if (early) return withEarlyQuestion(this, decision, early)
    }
    return decision
  }
  private *playActions(side = this.active): Flow {
    this.flags.actionPhase = 1
    this.rememberResponseBaseline(side, this.corp.credits)
    return yield* this.nextAction()
  }
  // A baseline belongs to the Runner’s previous pass. It is only needed
  // across a Corp play that could invalidate that pass.
  private rememberResponseBaseline(side: Side, credits: number) {
    this.responseBaseline = side === 'corp' && this.responsePass ? {
      grip: this.runner.hand.length, tags: this.runner.tags, credits,
      scores: this.flags.score, revealed: this.flags.revealed,
      stackChanges: this.stackInfo.changes, stackSize: this.runner.deck.length,
    } : undefined
  }
  // A pass on a draw or tag answer can become unsafe after the next
  // action. Keep the facts needed to compare threats across a paid play.
  private riskChanged({ stackChanges, stackSize, grip, tags, scores, revealed, credits }: ResponseBaseline, options: Option[]) {
    if (stackChanges !== this.stackInfo.changes && options.some(a => {
      const install = a[sourcePiece] && def(a[sourcePiece]).responseInstall
      return install === 'top' || (install === 'search' && stackSize !== this.runner.deck.length)
    })) return true
    const draw = options.some(a => a.abilityMode === 'draw') && !!this.runner.deck.length
    const removeTag = options.some(a => a.abilityMode === 'remove-tag')
    if (!draw && !removeTag) return false
    if (this.runner.hand.length < grip || this.runner.tags > tags) return true
    return !!this.corp.clicks && ((draw && (this.flags.score !== scores || this.flags.revealed !== revealed)) ||
      newlyFundedDamage(this, credits, draw))
  }
  private *nextAction(): Flow {
    if (this.payments.pending)
      return yield* Match.actionPhaseResolution.resolve({ g: this, timing: 'payment' }, this.payments.settle(this))
    return yield* this.beforeAction()
  }
  private static readonly actionPhaseResolution = mechanic('action-phase', function* (progress: ActionPhaseResolution): Flow {
    switch (progress.timing) {
      case 'payment': {
        const { g } = progress
        return yield* g.beforeAction()
      }
      case 'response': {
        return yield* progress.g.chooseAction(true, progress.combined)
      }
      case 'action': {
        return yield* Match.checkMemory({ g: progress.g })
      }
      case 'paid-ability': case 'score': case 'rez': {
        return yield* Match.checkMemory({ g: progress.g })
      }
      case 'memory': {
        const { timing: _, ...state } = progress
        const { g } = state
        if (g.heist && (isolatedSeat(g) ?? g.active) === 'runner')
          return yield* Match.actionPhaseResolution.resolve({ ...state, timing: 'heist' }, g.heist.offerExit(g))
        return yield* g.continueActions()
      }
      case 'heist': {
        const { g } = progress
        return yield* g.continueActions()
      }
      case 'actionEnd': {
        clearIntent(progress.g, 'response')
        const { g } = progress
        return yield* g.discardPhase(g.active)
      }
    }
  }, (child, state) =>
    state.timing === 'heist' ? child.exit :
    state.timing === 'paid-ability' || state.timing === 'score' || state.timing === 'rez'
      ? checkActivation(child, state.g.active, state.timing) :
    state.timing === 'memory' ? child.memory :
    state.timing === 'response' ? child.window('response') || child.choice === 'action' :
    child.event === state.timing, undefined, (progress, event) => {
    if (progress.timing === 'response' && event.kind === 'combined-window') progress.combined = true
  })

  private *beforeAction(): Flow {
    // Smart may fold the response window directly into the action menu.
    if (!this.distinctAction) this.upgradeTimingAt('window')
    const explicit = this.splitActionWindow() || !!this.responseRequest
    // An unavailable Mirrormorph action immediately grants credits and
    // rechecks the very same pass before the next decision.
    if (!this.distinctAction) this.responseBaseline = undefined
    if (explicit && !this.distinctAction)
      return yield* Match.actionPhaseResolution.resolve({ g: this, timing: 'response', combined: false }, this.window('response'))
    return yield* this.chooseAction(explicit, !explicit)
  }
  // On a final pass the other seat has already acted and passed. Only
  // another play by the active player can give it priority again.

  private *chooseAction(explicit: boolean, combine: boolean): Flow {
    const side = isolatedSeat(this) ?? this.active
    if (this.distinctAction && !this.actionMenu(side, combine, explicit).options.length) {
      this[side].clicks--
      this.gain(side, this.distinctAction.fallbackCredits, this.distinctAction.source)
      this.distinctAction = undefined
      return yield* this.nextAction()
    }
    this.responseBaseline = undefined
    return yield* Match.actionQuestion({ g: this, priority: !explicit ? 'response' : combine ? 'last' : undefined })
  }

  private static readonly actionChoice = reply(
    function* ({ g }: ActionOffer, { decision, index }: MenuAnswer): Flow {
      // Capture the before-action state only when the player acts. An
      // empty HQ can enable an already funded operation by drawing it.
      g.rememberResponseBaseline(decision.side, g.corp.hand.length ? g.corp.credits : 0)
      // A stop armed on the combined menu separates this still-open window.
      if (index === -1) return yield* g.nextAction()
      const o = decision.options[index]
      // Taking an action on the combined menu implicitly closes the
      // response window, just like both players passing on a split menu.
      if (!paidOptions.has(o)) {
        delete g.flags.hqWindow
        delete g.flags.damageWindow
        delete g.flags.operationWindow
      }
      if (o.kind === 'end-turn') return yield* g.finishActions()
      if (o.earlyAnswer) {
        queueEarlyAnswer(g, decision, o)
        return yield* g.finishActions()
      }
      g.upgradeTimingAt('play', paidOptions.has(o) || o.kind === 'install')
      const side = decision.side, pl = g[side]
      // Keep the selected copy through a suspended action, even when it
      // starts on a host or in the discard pile and changes zones.
      const selected = (p: Piece) => p.uid === o.card
      const target = o.card
        ? pl.hand.find(selected) ?? pl.other.find(selected) ?? g.activeCards().find(selected) ??
          g.installed('corp').find(selected) ?? pl.discard.find(selected)
        : undefined
      const source = o[sourcePiece] ?? basicSource(o.kind) ?? target
      const cost = o.kind === 'expend' ? 'expend' : undefined
      if (paidOptions.has(o)) return yield* Match.actionPhaseResolution.resolve({ g, timing: paidOrigin(o) }, g.controlled(side, o.exec!, source, cost))
      const kind = actionKind(o)
      // Count only clicks seen by this active copy. Refund before the
      // action resolves so the click can pay for a nested operation.
      for (const p of g.activeCards(side)) {
        const refund = def(p).repeatActionRefund
        if (!refund || p.marks.actionRefundTurn === g.serial) continue
        const key = 'clicksSpent:' + p.uid + ':' + kind
        g.flags[key] = (g.flags[key] || 0) + (o.clickCost ?? 1)
        if (g.flags[key] >= refund.threshold) {
          p.marks.actionRefundTurn = g.serial
          g.changeClicks(side, refund.clicks, p)
        }
      }
      // Standalone phase analysis has its own native iterator and no match driver.
      if (isolatedSeat(g)) return yield* Match.phaseAnalysisResolution.resolve({ g, kind, target }, g.controlled(side, o.exec!, source, cost))
      g.currentAction = {
        kind, target, source: typeof source === 'object'
          ? kind.startsWith('ability:') ? g.resources.ability(source, cost) : g.resources.card(source, cost)
          : source === basicSource(kind) ? undefined : source,
      }
      g.enterAction()
      const exec = o.exec!
      return yield* exec()
    })

  private static readonly actionQuestion = domainQuestion({ choose: 'action' },
    ({ g, priority }: ActionOffer) => g.actionMenu(isolatedSeat(g) ?? g.active, !!priority, priority !== 'response'), Match.actionChoice, true)

  private static readonly phaseAnalysisResolution = mechanic('phase-analysis', ({ g, ...action }: Table & ActiveAction) => g.finishAction(action), _child => false)

  private enterAction() {
    if (!this.currentAction) return
    const { kind, source } = this.currentAction
    leaveAction.set(this, this.enterAbility({ g: this, side: this.active, source: source ?? basicSource(kind) }))
  }

  private closeAction() {
    leaveAction.get(this)?.()
    leaveAction.delete(this)
    this.currentAction = undefined
  }

  private *finishAction({ kind, target }: ActiveAction): Flow {
    const action = 'action:' + kind
    this.flags.acted = 1
    this.distinctAction = undefined
    this.flags.actionRepeat = this.flags[action] = (this.flags[action] || 0) + 1
    this.flags.actions = (this.flags.actions || 0) + 1
    if (this.flags.actionRepeat === 1) this.flags.distinct = (this.flags.distinct || 0) + 1
    this.flags.expend = +(action === 'action:expend')
    this.flags.resourceAction = +(action.startsWith('action:ability:') && target?.card.type === 'resource')
    return yield* Match.actionPhaseResolution.resolve({ g: this, timing: 'action' }, this.emit('action', target))
  }

  private static *checkMemory(state: Table): Flow {
    state.g.check()
    return yield* Match.actionPhaseResolution.resolve({ ...state, timing: 'memory' }, enforceMemory(state.g))
  }

  private *continueActions(): Flow {
    // CR 5.4.3 skips every remaining action-phase window, including
    // the opportunity to score that normally follows the last click.
    if (this.flags.terminal) return yield* this.finishActions()
    return yield* this.nextAction()
  }
  private *finishActions(): Flow {
    this.responseBaseline = undefined
    this.flags.actionPhase = 0
    if (isolatedSeat(this)) return yield* this.emit('actionEnd')
    return yield* Match.actionPhaseResolution.resolve({ g: this, timing: 'actionEnd' }, this.emit('actionEnd'))
  }

  private *discardPhase(side: Side): Flow {
    const size = this.handSize(side)
    if (!this.flags.skipDiscard && size < 0 && side === 'runner' && !this.mod('cannotFlatline')) {
      this.fatal = { kind: 'handSize', limit: size }
      const entry = this.effect('handLimit', L.runner(L.text('Runner’s maximum hand size is {n} at discard', { n: size })),
        ruleOrigin('discard'))
      this.finish('corp', 'flatline', undefined, { entry })
    }
    return yield* this.chooseDiscard({ g: this, discards: [] })
  }
  private *chooseDiscard(state: DiscardPhase): Flow {
    const { discards } = state
    const side = isolatedSeat(this) ?? this.active
    if (!this.flags.skipDiscard && this[side].hand.length - discards.length > Math.max(0, this.handSize(side)))
      return yield* Match.discardCard(state)
    for (const p of discards) {
      this.move(p, 'discard')
      p.marks.discarded = this.serial
    }
    if (discards.length)
      return yield* Match.turnEndResolution.resolve({ g: this, side, count: discards.length, timing: 'discard' }, this.emit('discard'))
    return yield* this.endWindow(side)
  }
  private static readonly cardDiscarded = reply(
    (state: DiscardPhase, p: Piece | undefined) => {
      if (p) state.discards.push(p)
      return state.g.chooseDiscard(state)
    })
  private static readonly discardCard = ask({ choose: 'discard-to-hand-size' },
    ({ g, discards }: DiscardPhase) => {
      const side = isolatedSeat(g) ?? g.active, size = g.handSize(side)
      const hand = g[side].hand.filter(t => !discards.includes(t))
      return g.pick(side, msg('Discard down to {0} cards', size), hand,
        false, undefined, { purpose: 'discard', discardCount: hand.length - Math.max(0, size) })
    }, Match.cardDiscarded)
  private static readonly turnEndResolution = mechanic('turn-end', function* (progress: TurnEndResolution): Flow {
    switch (progress.timing) {
      case 'discard': {
        const { g, side, count } = progress
        g.report({ kind: 'discard', side, count },
          L.lower(L.line(side, 'other', L.text(side === 'corp' ? 'Corp discards {n}' : 'Runner discards {n}', { n: count }))))
        return yield* g.endWindow(side)
      }
      case 'end-window': {
        const { g, side } = progress
        g[side].clicks = 0
        return yield* Match.turnEndResolution.resolve({ g, side, timing: 'turnEnd' }, g.emit('turnEnd'))
      }
      case 'turnEnd': {
        clearIntent(progress.g, 'end-window')
        const { g, side } = progress
        for (const p of g.rig) if (p.marks.muted === g.serial) delete p.marks.muted
        g.check()
        g.mission?.check(g, side)
        if (g.heist && side === 'runner')
          return yield* Match.turnEndResolution.resolve({ g, side, timing: 'heist' }, g.heist.endTurn(g))
        return yield* g.changeSides(side)
      }
      case 'heist': {
        const { g, side } = progress
        return yield* g.changeSides(side)
      }
    }
  }, (child, state) =>
    state.timing === 'heist' ? child.mechanic === 'extraction' :
    state.timing === 'end-window' ? child.window(state.timing) :
    child.event === state.timing)
  private *endWindow(side: Side): Flow {
    return yield* Match.turnEndResolution.resolve({ g: this, side, timing: 'end-window' }, this.window('end-window'))
  }

  private *changeSides(side: Side): Flow {
    if (this.objective?.expires(side, this.turn)) this.finish(other(side), 'turnEnded')
    if (isolatedSeat(this)) return
    this.active = side === 'runner' && this.flags.additionalRunnerTurns ? side : other(side)
    return yield* this.startTurn()
  }
  subs(ice: Piece) {
    return iceSubs(this, ice)
  }
  printedLeft(ice: Piece, source: Piece): number {
    return printedLeft(this, ice, source)
  }
  breakLimit(ice: Piece, source: Piece): number {
    return breakLimit(this, ice, source)
  }
  breakSubs(p: Piece, n: number, targets?: BreakTargets, creditsPaid?: number, action?: CardAction): Flow {
    return breakSubs(this, p, n, targets, creditsPaid, action)
  }
  private stopRun(r: Run, cause?: Piece | 'jack', row?: CascadeRow, action?: CardAction) {
    if (r.ended) return
    if (row && !r.flags.offRun) this.cascades.effect({ kind: 'endRun' }, row)
    r.ended = true
    // Prevention can return after the firing ability has left its scope.
    const fired = row && cause && cause !== 'jack' ? this.cascades.firingEntry(row, cause) : undefined
    reportRunStop(this, r, cause, fired, action)
  }
  *jackOut(): Flow {
    const r = this.run
    if (!r || r.flags.gripRunCost > this.runner.hand.length || r.flags.noJackOut || r.flags.jackUntilEncounter || r.flags.stackJack && this.installed('runner').length < r.flags.stackJack) return
    r.flags.stopJack = 0
    return yield* Match.runInterruptResolution.resolve({ g: this, run: r, event: 'jackOut' }, this.emit('jackOut'))
  }
  private static readonly runInterruptResolution = mechanic('run-interrupt', function* (progress: RunInterruptResolution): Flow {
    switch (progress.event) {
      case 'jackOut': {
        const { g, run } = progress
        if (!run.flags.stopJack) g.stopRun(run, 'jack', g.cascades.current)
        if (!run.flags.stopJack && g.observes('jackedOut')) return yield* g.emit('jackedOut')
        return
      }
      case 'wouldEndRun': {
        const { g, run, source, row } = progress
        if (!run.preventEnd) g.stopRun(run, source, row, progress.action)
        else if (!run.flags.runnerEnd) {
          run.flags.preventedStop = 1
          // The interrupt resolves in its own context. Credit only the row
          // that actually requested the stop, never an outer instruction.
          if (row) g.cascades.prevent({ kind: 'endRun', source: run.preventEnd }, row)
        }
        return
      }
    }
  }, (child, state) => child.event === state.event)
  endRun() {
    if (!this.run) return
    // A prohibition on this ice's subroutines leaves other abilities,
    // including paid abilities on that very ice, free to end the run.
    if (this.run.flags.noEtr && this.firingIce === this.run.ice) return
    const action = this.effectAction
    if (this.mod('interceptEndRun')) {
      this.run.flags.runnerEnd = +(this.effectSide === 'runner')
      this.run.wouldEnd = { source: this.effectSource, row: this.cascades.current, action }
    } else this.stopRun(this.run, this.effectSource, this.cascades.current, action)
  }
  *resolveEndRun(): Flow {
    const r = this.run
    if (!r?.wouldEnd) return
    const { source, row, action } = r.wouldEnd
    r.wouldEnd = undefined
    r.preventEnd = undefined
    const interrupt = this.emit('wouldEndRun', source && !this.sourceAudience(source) ? source : undefined)
    return yield* Match.runInterruptResolution.resolve({ g: this, run: r, source, row, action, event: 'wouldEndRun' }, interrupt)
  }

  runFee(server: string) {
    return runCosts(this, server).fee
  }
  // Keep first encounters live across nested encounters, but only while
  // that same ice remains installed and rezzed (Bankhar, ZATO).
  readonly firstEncounters: Piece[] = []
  fireSub(ice: Piece, s: Subroutine): Flow {
    return fireSub(this, ice, s)
  }
  encounterIce(ice: Piece, passing?: Site, previousRun?: Run): Flow {
    return encounterIce(this, ice, passing, previousRun)
  }
  makeRun(server: string, source?: Piece, props?: Partial<Run>): Flow {
    return makeRun(this, server, source, props)
  }
  *breach(server: string, scope?: 'off-run' | { previousRun?: Run }, skipRoot = false, firstHQ?: Piece): Flow {
    // An off-run breach has its own access count and cannot inherit bonuses
    // from a run whose end-of-run abilities are still resolving.
    const previous = this.run
    const r = previous && scope !== 'off-run' ? previous : offRun(server)
    if (r.flags.blockAttackedBreach && r.server === server) return
    const extra = {
      ...(skipRoot && !r.flags.skipRoot && { restoreRoot: true }),
      ...(firstHQ && { chosenHQ: firstHQ.uid }),
      ...(this.activeCards().some(p => def(p).on?.cleanBreach) && { changed: r.flags.changedAccess || 0 }),
    }
    if (firstHQ) r.flags['chosenHQ:' + firstHQ.uid] = 1
    if (skipRoot) r.flags.skipRoot = 1
    const standalone = previous !== r ? { previousRun: previous } : undefined
    const attacked = scope === 'off-run' ? undefined : scope
    // Only the attacked breach inherits the run. Additional breaches can
    // be granted by a different ability even before that run finishes.
    const origin = attacked ? runOrigin(r) : this.resources.grantingAction()
    this.run = r
    const phase = r.phase
    const preBreachExtra = r.extra
    r.extra += r.flags['bonus:' + server] || 0
    delete r.flags['bonus:' + server]
    r.flags['breaching:' + server] = 1
    const existing = (this.mission || this.heist) && this.servers.some((s) => s.id === server)
    const archiveSize = existing && this.mission ? this.corp.discard.length : undefined
    this.mission?.begin()
    return yield* Match.breachServerResolution.resolve({
      g: this, server, run: r, standalone, phase, preBreachExtra, existing, archiveSize, attacked, ...extra,
    }, breachCards(this, server, scope === 'off-run', origin))
  }
  private static readonly breachServerResolution = mechanic('breach-server', function* (state: Table & {
      restoreRoot?: boolean; chosenHQ?: string; changed?: number; afterBreach?: true
      server: string; run: Run; standalone?: { previousRun?: Run }; phase: Run['phase']; preBreachExtra: number
      existing?: boolean; archiveSize?: number; attacked?: { previousRun?: Run }
    }): Flow {
      const { g, server, run, standalone, phase, preBreachExtra, existing, archiveSize, attacked } = state
      if (state.afterBreach) return yield* finishRun({ g, previousRun: attacked?.previousRun })
      if (state.changed !== undefined && state.changed === (run.flags.changedAccess || 0)) {
        const { changed, ...finished } = state
        return yield* Match.breachServerResolution.resolve(finished, g.emit('cleanBreach'))
      }
      for (const settle of ruleIndex().breachEffects) settle(g, run, server)
      if (server === run.server) run.flags.completedBreach = 1
      if (state.chosenHQ) delete run.flags['chosenHQ:' + state.chosenHQ]
      if (state.restoreRoot) delete run.flags.skipRoot
      run.extra = preBreachExtra
      run.phase = phase
      delete run.flags['breaching:' + server]
      g.run = standalone ? undefined : run
      if (archiveSize !== undefined) g.mission?.breached(g, server, archiveSize)
      if (existing) g.heist?.breached(g, server)
      g.mission?.resolve(g)
      if (standalone) g.run = standalone.previousRun
      if (attacked && g.observes('afterAttackedBreach'))
        return yield* Match.breachServerResolution.resolve({ ...state, afterBreach: true }, g.emit('afterAttackedBreach'))
      if (attacked) return yield* finishRun({ g, previousRun: attacked.previousRun })
    }, child => child.breach || child.event === 'cleanBreach' || child.event === 'afterAttackedBreach');
  *access(p: Piece, scope?: BreachStep | { protectAgenda: Piece }): Flow {
    if (this.flags['skipAccess:' + p.uid] || (p.rezzed && def(p).noAccess)) return
    if (this.run?.flags.noAccess || this.run?.flags.singleAccess && this.run.accessed) return
    const step = scope && 'breach' in scope ? scope : undefined
    let protectedRun: Run | undefined
    if (scope && 'protectAgenda' in scope && p.card.type === 'agenda' && this.run) {
      protectedRun = this.run
      protectedRun.protectedAccess = { card: p, source: scope.protectAgenda.id }
    }
    const access = Object.freeze({ id: p.id, from: accessOrigin(p), index: step?.index ?? 1, total: step?.total })
    const source = this.accessedRoot
    if (this.mission || this.cardPoolVersion >= 7 && access.from === 'archives') {
      this.mission?.begin()
      this.accessedRoot = this.servers.find((s) => s.root.includes(p))?.id
    }
    const data = { g: this, p, access, source, step, run: this.run, zone: p.zone, previous: this.accessing, protectedRun }
    if (p.zone === 'discard' && this.run?.flags['breaching:archives'])
      return yield* Match.accessCardResolution.resolve({ ...data, event: 'beforeArchivesAccess' }, this.emit('beforeArchivesAccess', p))
    const fee = p.zone === 'installed' ? this.mod('accessCost', p) : 0
    if (fee) {
      if (this.money('runner') < fee) {
        this.log(L.run(L.msg('Cannot pay {0}₡ to access this card.', fee)))
        return yield* this.finishAccess(data)
      }
      return yield* Match.accessPayment({ ...data, fee })
    }
    return yield* this.revealAccess(data)
  }
  private static readonly accessPayment = ask({ choose: 'access-fee' },
    ({ g, fee }: RevealAccess & { fee: number }) => g.yes('runner', L.msg('Pay {0}₡ to access this card?', fee), g.corp.identity),
    function* ({ fee, ...data }, yes): Flow {
      if (!yes) return yield* data.g.finishAccess(data)
      return yield* Match.accessCardResolution.resolve({ ...data, event: 'access-cost' },
        data.g.fund('runner', fee))
    })
  // Keep access history for both individually resolved and batched cards.
  // An access replaced by hosting the candidate never reaches this point.
  noteAccess(p: Piece, server?: string) {
    p.rememberInstalled()
    // A standalone access during a run is not part of that breach.
    if (server) this.heist?.accessed(server)
    delete this.flags["forceTrash:" + p.uid]
    if (p.card.trash != null && (this.rig.some(t => def(t).tracksTrashAccess) ||
        this.deckIncludes('runner', d => !!d.tracksTrashAccess)))
      this.flags.trashableAccess = (this.flags.trashableAccess || 0) + 1
    this.flags.accessed = 1
    this.heist?.observe(p)
    const r = this.run
    if (!r) return
    r.accessed++
    if (p.zone === 'deck') r.flags.rdAccessed = (r.flags.rdAccessed || 0) + 1
    if (p.zone === 'hand' && r.flags['breaching:hq']) r.flags['seenHQ:' + p.uid] = this.flags['breach:hq']
  }
  private static readonly accessCardResolution = mechanic('access-card', function* (progress: AccessCardResolution): Flow {
    switch (progress.event) {
      case 'access-cost': {
        const { event: _, ...data } = progress
        return yield* data.p.zone === data.zone ? data.g.revealAccess(data) : data.g.finishAccess(data)
      }
      case 'beforeArchivesAccess': {
        const { event: _, ...data } = progress
        if (data.g.run?.flags.skipArchivesCard) {
          delete data.g.run.flags.skipArchivesCard
          return yield* data.g.finishAccess(data)
        }
        if (data.p.zone === 'discard') return yield* data.g.revealAccess(data)
        return yield* data.g.finishAccess(data)
      }
      case 'accessEnd': {
        const { event: _, result, ...data } = progress
        return yield* data.g.closeAccess(data, result)
      }
      case 'free-steal': {
        const { event: _, ...data } = progress
        return yield* data.g.finishAccess(data, { kind: 'stolen' })
      }
      case 'access': {
        const { event: _, zone, run, ...data } = progress
        const { g, p } = data
        if (p.zone === zone && !run?.ended) return yield* accessDecision(data)
        return yield* g.finishAccess(data)
      }
    }
  }, (child, state) =>
    state.event === 'access-cost' ? child.paying : state.event === 'free-steal' ? child.agenda : child.event === state.event || state.event === 'access' && child.uninstall)
  private *revealAccess({ run, zone, access, ...data }: RevealAccess): Flow {
    const { p, step } = data
    this.noteAccess(p, step?.breach.site.id)
    const audience = (this.mod('revealAccess', p) ? undefined : accessAudience(p))
    this.accessing = { piece: p, access, audience }
    // A breach owns its ordinary accesses, even inside a run event.
    const via = step ? [] : this.attribution(p)
    this.transcript.append(L.run(L.text('Access {card}', { card: L.card(p) }), ...via), audience,
      { kind: 'run', side: 'runner', access }, step && (step.breach.origin ?? ruleOrigin('access')))
    if (audience) this.disclose()
    if (!isVisible('runner', p)) this.disclose()
    if (p.card.type === 'agenda' && run?.freeStealTitles?.delete(p.id)) {
      // The next matching access consumes the waiver even if stealing is prohibited.
      if (!run.flags.noSteal && !this.protectedBy(p) && !this.mod('noSteal', p))
        return yield* Match.accessCardResolution.resolve({ ...data, event: 'free-steal' }, this.agenda(p, 'runner', true, step?.breach.origin))
    }
    if (this.runner.identity.marks['removeOnAccess:' + p.id])
      return yield* Match.accessCardResolution.resolve({ ...data, zone, run, event: 'access' }, this.uninstall(p, 'removed'))
    const triggers = this.triggers({ event: 'access', target: p, intrinsic: accessAbility(this, p) && true })
    return yield* Match.accessCardResolution.resolve({ ...data, zone, run, event: 'access' }, triggers)
  }

  *finishAccess(data: Access, result?: AccessResult): Flow {
    const { p, previous, source, step, protectedRun } = data
    // Older saves tracked the root only for missions. If resumed during a
    // root access, the breach still identifies the original installed copy.
    if (this.cardPoolVersion >= 7 && this.accessing?.piece === p &&
        this.accessing.access.from === 'archives' && !this.accessedRoot) {
      const visited = step?.breach.visited
      if (!visited?.has(p.uid + ':discard') && (p.zone === 'installed' || visited?.has(p.uid + ':installed')))
        this.accessedRoot = 'archives'
    }
    if (result?.kind !== 'stolen' && result?.kind !== 'trashed' && this.accessing?.piece === p && this.observes('accessEnd', p))
      return yield* Match.accessCardResolution.resolve(
        { g: this, p, previous, source, step, protectedRun, result, event: 'accessEnd' }, this.emit('accessEnd', p))
    return yield* this.closeAccess(data, result)
  }
  private *closeAccess({ p, previous, source, step, protectedRun }: Access, result?: AccessResult): Flow {
    this.accessing = previous
    this.accessedRoot = source
    this.mission?.resolve(this)
    if (protectedRun) delete protectedRun.protectedAccess
    if (step) return yield* advanceBreach(step, p.id, result)
  }
  private advance(d: Decision | undefined, input: number) {
    if (this.program) return this.program.next(input)
    if (!d) throw Error('Missing live decision')
    try {
      const step = answerQuestion(d, input)
      if (!step.done || !this.currentAction) return step
      // A run, installation or other action ends when all its effects have
      // resolved. The action phase owns this rule, regardless of what the
      // last card did or how many interruptions it handled.
      const action = this.currentAction
      this.closeAction()
      return this.finishAction(action).next()
    } catch (error) {
      if (this.currentAction) this.closeAction()
      throw error
    }
  }
  private next(input = 0) {
    try {
      this.transitions = 0
      let n = this.advance(this.current, input)
      // Auto-select only a lone forced card. Access, revealing information,
      // optional choices, jack out and ordered subroutines retain their UI.
      while (
        !n.done &&
        n.value.phase === 'choice' &&
        n.value.options.length === 1 &&
        n.value.options[0].kind === 'select'
      ) {
        const d = n.value
        if (d.reviewTarget || d.options[0].replaces?.length || d.options[0].serverInstall || this.manualTiming(d.side)) break
        this.logSelection(d.side, L.event(d.promptMessage ?? L.msg('Select'), d.options[0].labelMessage!))
        n = this.advance(d, 0)
      }
      if (n.done || !n.value.options.length) throw Error('Invalid rules continuation')
      // Some abilities show the top card only on the decision itself.
      const focus = n.value.focus
      if (focus?.zone === 'deck' && focus !== this.reveal) this.disclose()
      this.current = n.value
      this.check()
    } catch (error) {
      if (error !== Halt) throw error
      this.current = { side: this.winner === 'draw' ? this.active : this.winner!, phase: 'finished', options: [] }
    }
    this.heist?.observeBoard(this)
  }
  // Match metadata supplies the HMAC seed and original lists on restore.
  // Bind them to the opening without copying either into the history.
  dealFingerprint() {
    const lists = [this.lists.corp, this.lists.runner].map(list =>
      Object.keys(list).sort().map(id => [id, list[id]]))
    return createHash('sha256').update(JSON.stringify([this.seed, lists])).digest('base64url')
  }

  /** Private identities of the pending actions, in the order sent to players. */
  menu(): string[] {
    return semanticIds(this.current)
  }
  // Read a visible rule mode directly before applying the move. Recovery
  // identities and the rest of the menu stay private to the engine.
  playbackMode(side: Side, key: string) {
    if (control(key)) return
    const index = this.wireIndex(side, key)
    const option = this.current.options[index]
    if (option.kind === 'choice') return publicMode(option[choiceValue])
  }
  // A refreshed offer must never interpret a click from an older tab.
  // Reserve leading zeroes for these temporary keys. Keep the logical
  // generation unchanged so replay needs no synthetic move.
  reissueMenu(offer: string) {
    const tag = createHmac('sha256', choiceKeys.get(this) ?? this.seed).update('reissue/' + offer + '/' + this.generation).digest('hex').slice(0, 24)
    this.reissued = '0' + BigInt('0x' + tag)
  }
  get reissuedMenu() { return this.reissued !== undefined }
  private get wireGeneration() { return this.reissued ?? this.generation }
  signChoice(kind: 'offer' | 'prepare' | 'respond' | 'next' | 'archives', value: unknown) {
    if (!this.wire) return
    const { version, scope, branch } = this.wire
    return createHmac('sha256', choiceKeys.get(this) ?? this.seed)
      .update(stableJSON([version, kind, scope, branch, this.wireGeneration, value]))
      .digest('base64url')
  }
  wireKey(index: number) {
    const prefix = this.wireGeneration + '.'
    if (!this.wire) return prefix + index
    const d = this.current, o = d.options[index]
    const design = namedDesign(o)
    const token = this.signChoice('offer', [pricedChoice(d, o), wireTerms(o), d.funding?.cost])
    return prefix + token + (design ? '/' + design : '')
  }
  private wireIndex(side: Side, key: string) {
    const invalid = () => new InvalidPick('Invalid or stale input')
    if (side !== this.current.side || !key.startsWith(this.wireGeneration + '.')) throw invalid()
    if (!this.wire) {
      const i = Number(key.slice(key.indexOf('.') + 1))
      if (!this.current.options[i] || key !== this.wireKey(i)) throw invalid()
      return i
    }
    // Never trust a submitted index or name. Match only a currently
    // eligible option with the same authenticated price and mode.
    const design = key.includes('/') ? key.slice(key.indexOf('/') + 1) : undefined
    let match = -1
    for (const [i, o] of this.current.options.entries()) {
      if (namedDesign(o) !== design || key !== this.wireKey(i)) continue
      if (match !== -1) throw invalid()
      match = i
    }
    if (match === -1) throw invalid()
    return match
  }
  // Check a batch against one fresh offer, in the submitted order. Never
  // retain a signature across a change of price, branch or eligibility.
  private selectedOptions(side: Side, keys: string[]) {
    const { options } = this.current
    const invalid = () => new InvalidPick('Invalid or stale input')
    if (side !== this.current.side || keys.length > options.length) throw invalid()
    if (!this.wire || keys.length === 1) return keys.map(k => options[this.wireIndex(side, k)])
    const slots = new Map(keys.map((key, i) => [key, i]))
    if (slots.size !== keys.length) throw invalid()
    const selected: Option[] = []
    let found = 0
    for (let i = 0; i < options.length; i++) {
      const slot = slots.get(this.wireKey(i))
      if (slot === undefined) continue
      if (selected[slot]) throw invalid()
      selected[slot] = options[i]
      found++
    }
    if (found !== keys.length) throw invalid()
    return selected
  }
  // The recorder advances a batch one choice at a time. Keep private copy
  // handles and the identity of the pending effect inside the engine.
  plannedPicks(side: Side, keys: string[]) {
    const d = this.current
    const selected = this.selectedOptions(side, keys)
    const pick = selected[0]?.mode === 'skip-faceup' ? planArchivesDeclines(this, d, selected) : planPicks(d, selected)
    return (step: number) => pick(this.current, step)
  }
  // Authenticate the complete offer once, independently of ordinary access
  // keys. Reordering the menu or translating a label cannot change its price.
  archivesQuote() {
    const d = this.current
    if (d.side !== 'runner' || !d.options.some(o => o.archives)) return
    const rows = d.options.map(o => stableJSON([pricedChoice(d, o), wireTerms(o),
      o.archives?.safe, o.archives?.steal, o.archives?.tools.map(tool => stableJSON(tool)).sort()])).sort()
    return this.signChoice('archives', [d.funding?.cost, rows])
  }

  watchArchivesDecisions() {
    const barrier = this.disclosure
    return () => this.disclosure === barrier ? this.current : undefined
  }
  // The offered menu stays valid. These preferences first affect automatic
  // decisions reached after the outstanding choice.
  applyTiming({ side, settings, forget }: PendingTiming) {
    // Both seats can privately revoke a pass while one menu is open.
    // Only an actual start-window pass may authorize a new one.
    if (forget) for (const seat of sides)
      for (const owner of forget[seat] ?? []) delete this.turnPasses?.[seat]?.[owner]
    if (this.prepared?.side === side && (settings.holding !== undefined || settings.manualWindows !== undefined ||
        (settings.stops && changesPriority(this.policies[side], settings.stops))))
      this.prepared = undefined
    if (settings.holding !== undefined) this.holds[side] = settings.holding
    if (side === 'runner' && settings.reviewPrograms !== undefined) {
      if (settings.reviewPrograms) this.installs.reviewPrograms = true
      else delete this.installs.reviewPrograms
    }
    if (settings.manualFunding !== undefined) this.manualFunding[side] = settings.manualFunding
    if (settings.manualWindows !== undefined) this.manualWindows[side] = settings.manualWindows
    if (settings.stops) this.policies[side] = { ...settings.stops }
    const { prepared } = settings
    if (prepared !== undefined)
      this.prepared = prepared === 'prepare/cancel' ? undefined : this.preparation(side)?.plans.get(prepared)
  }
  apply(side: Side, key: string, plan: MovePlan = {}) {
    const { reviewPrograms, trashInstalled, breakPlan, fundingPlan, discards, pickKeys, orderKeys, passOnApproach, keepTurnPass, reverseGroups } = plan
    if (reverseGroups !== undefined && (reverseGroups !== true || Object.keys(plan).length !== 1 ||
        control(key) || !this.current.splitEffects || this.current.splitGroupA !== undefined))
      throw new InvalidPick('That action is unavailable')
    const policy = key.startsWith('stop/') ? parseStop(key, side) : undefined
    if (key.startsWith('stop/') && !policy) throw new InvalidPick('Invalid stop')
    if (key === 'review-programs' && side !== 'runner') throw new InvalidInstall('Invalid install plan')
    if (reviewPrograms !== undefined) {
      if (side !== 'runner' || control(key) || trashInstalled || breakPlan || fundingPlan ||
          discards || pickKeys || orderKeys || passOnApproach || keepTurnPass)
        throw new InvalidInstall('Invalid install plan')
      validateProgramReview(this.current.options[this.wireIndex(side, key)], reviewPrograms)
    }
    if (keepTurnPass !== undefined && (keepTurnPass !== true || control(key) || passOnApproach || orderKeys ||
        pickKeys || discards || breakPlan || trashInstalled)) throw new InvalidPick('Invalid turn pass')
    if (passOnApproach !== undefined && (passOnApproach !== true || control(key) || orderKeys || pickKeys ||
        discards || breakPlan || trashInstalled)) throw new InvalidPick('Invalid approach and pass')
    if (orderKeys !== undefined && (orderKeys[0] !== key || control(key) || !this.current.turnOrder ||
        pickKeys !== undefined || discards !== undefined || breakPlan !== undefined || trashInstalled !== undefined))
      throw new InvalidPick('Invalid ability order')
    if (key === 'cancel-order' && (side !== this.actingSeat || !suspendedOrder(this, side)))
      throw new InvalidPick('No order in progress')
    if (pickKeys !== undefined && (pickKeys[0] !== key || control(key) ||
        discards !== undefined || breakPlan !== undefined || trashInstalled !== undefined))
      throw new InvalidPick('Invalid card selection')
    if (discards !== undefined && (breakPlan !== undefined || trashInstalled !== undefined || control(key)))
      throw new InvalidDiscard('Invalid discard plan')
    if (this.winner) throw Error('Match finished')
    if (breakPlan !== undefined && (trashInstalled !== undefined || control(key)))
      throw new InvalidBreak('Invalid subroutine selection')
    if (trashInstalled !== undefined && control(key)) throw new InvalidInstall('Invalid install plan')
    if (fundingPlan !== undefined) {
      if (control(key) || trashInstalled !== undefined || breakPlan !== undefined || discards !== undefined ||
          pickKeys !== undefined || orderKeys !== undefined || passOnApproach !== undefined || keepTurnPass !== undefined)
        throw new InvalidPick('That action is unavailable')
      Payments.plan(this.current, this.wireIndex(side, key), fundingPlan)
    }
    deferredChoices.delete(this)
    this.responsePlayed = false
    const barrier = this.disclosure
    if (responseControl(key)) {
      const options = this.responseOptions(side)
      if (!options) throw new InvalidPick('The paid window has closed')
      const choice = key === 'respond' ? undefined : options.find(o => this.responseKey(side, o) === key)
      if (!choice && key !== 'respond') throw new InvalidPick('Invalid or stale response')
      this.responseRequest = { side, choice: choice && this.responseChoice(side, choice) }
    }
    if (control(key)) {
      this.moveOutcomes.length = 0
      this.resources.reset()
      this.transcript.resetDetails()
      this.cascades.reset(key === 'concede')
    }
    if (key === 'concede') {
      this.pendingApproach = undefined
      this.prepared = undefined
      this.winner = other(side)
      this.winCondition = 'concession'
      this.reason = winLabels.concession
      this.resultOrigin = ruleOrigin('concession')
      this.transcript.from(L.concede(side), this.resultOrigin)
      this.current = { side: this.winner, phase: 'finished', options: [] }
    } else if (responseControl(key)) {
      this.disclose()
      this.next(-1)
    } else if (key === 'windows') {
      this.manualWindows[side] = !this.manualWindows[side]
    } else if (key === 'cancel-order') {
      suspendedOrder(this, side)!.turnOrder!.cancel()
    } else if (key === 'review-programs') {
      this.applyTiming({ side, settings: { reviewPrograms: !this.installs.reviewPrograms } })
    } else if (key === 'funding') {
      this.applyTiming({ side, settings: toggleFunding({ stops: this.policies[side], manualFunding: this.manualFunding[side] }) })
    } else if (key === 'hold') {
      this.holds[side] = !this.holds[side]
    } else if (policy) {
      this.policies[side][policy.name] = policy.mode
      if (policy.name === 'payment') this.manualFunding[side] = false
    } else {
      const d = this.current
      const i = this.wireIndex(side, key)
      const option = d.options[i]
      if (keepTurnPass) {
        if (option.kind !== 'continue' || d.window !== 'start-window' || !this.canKeepTurnPass(d))
          throw new InvalidPick('This turn pass cannot be kept')
        const quote = turnPassQuote(this, side, priorityOptions(d), this.stackInfo.changes)
        const saved = (this.turnPasses ??= {})[side] ??= {}
        saved[this.active] = quote
      }
      const shortcut = passOnApproach ? this.approachShortcut() : undefined
      if (passOnApproach && shortcut?.option !== option)
        throw new InvalidPick('This approach cannot be passed automatically')
      const picks = pickKeys && this.plannedPicks(side, pickKeys)
      if (orderKeys) d.turnOrder!.schedule(d.options, this.selectedOptions(side, orderKeys))
      const paidSub = breakPlan !== undefined && d.focus && option.answer && option.paidSub
        ? planPaidSub(this, d.focus, option.paidSub, breakPlan) : undefined
      if (breakPlan !== undefined && !paidSub) this.selectedBreak = plannedBreak(option, breakPlan)
      if (discards !== undefined) validateDiscards(d, option, this[side].hand, discards)
      if (trashInstalled !== undefined) {
        if (side === 'runner') planProgramInstall(d, option, trashInstalled)
        else this.installs.plan = planServerInstall(this, d, option, trashInstalled)
      }
      if (typeof reviewPrograms === 'string') this.installs.programTarget = { incoming: option.card!, target: reviewPrograms }
      else if (reviewPrograms) this.installs.reviewPrograms = true
      const pending = this.prepared?.side === 'runner' ? undefined : this.pendingApproach
      const completingIntent = option.kind === 'continue' && this.priorityIntent?.state === 'queued' &&
        this.priorityIntent.window === d.window && this.priorityIntent.side !== side
      const completingMovement = completingIntent && d.window === 'movement'
      if (this.prepared) this.prepared = afterDecision(this.prepared, d, option)
      this.pendingApproach = undefined
      this.moveOutcomes.length = 0
      this.resources.reset()
      this.transcript.resetDetails()
      this.cascades.reset()
      if (reverseGroups) {
        d.reverseGroups = true
        try { this.next(i) } finally { delete d.reverseGroups }
      } else if (paidSub) {
        this.next(i)
        const target = paidSub(this.current)
        if (target >= 0) this.next(target)
      } else if (picks) {
        for (let step = 0; ; step++) {
          const target = picks(step)
          if (target < 0) break
          this.next(target)
        }
      } else if (discards !== undefined) {
        if (option.kind === 'end-turn') this.next(i)
        // Feed the ordinary discard choices in order. A lone forced card
        // may already have been picked. Never consume an unrelated prompt.
        for (const [j, uid] of discards.entries()) {
          const next = this.current
          if (next.phase !== 'choice' || next.side !== side) break
          const target = next.options.findIndex(a => a.discardCount === discards.length - j && a.card === uid)
          if (target < 0) break
          this.next(target)
        }
      } else if (passOnApproach) {
        // An inward play can resolve entirely inside next(), even if it
        // leaves the Runner's install menu unchanged. A plain pass is safe.
        const inwardPlay = this.prepared?.window === 'inward' &&
          this.prepared.choice !== 'pass' && this.prepared.choice !== 'ask'
        this.next(i)
        if (!inwardPlay && shortcut?.matches(this.current)) this.passApproach(side)
        else if (side === 'runner' && this.current.side === 'corp' && !inwardPlay && shortcut &&
            (this.current.window === 'inward' || this.priorityIntent?.window === 'movement' && this.priorityIntent.state === 'queued'))
          this.pendingApproach = shortcut.expected
      } else if (pending && side === 'corp' && option.kind === 'continue' && (d.window === 'inward' || completingMovement)) {
        // A hold can be consumed by next(). Check the Runner's preferences
        // first. Every actual play, including a rez, already dropped the plan.
        const run = this.run!
        const position = completingMovement ? Math.max(0, run.position - 1) : run.position
        const ice = this.servers.find(s => s.id === run.server)?.ice[position - 1]
        const smart = !this.holds.runner && (!ice || this.policy('runner', 'inward') === 'smart') &&
          this.policy('runner', ice ? 'approach-ice' : 'approach-server') === 'smart'
        this.next(i)
        if (smart && this.run === run && this.disclosure === barrier) {
          if (completingMovement && this.current.side === 'corp' && this.current.window === 'inward')
            this.pendingApproach = pending
          else if (run.ice === ice && offerKey(run, this.current, this.legacyChoices) === pending) {
            this.disclose()
            this.passApproach('runner')
          }
        }
      } else if (trashInstalled === undefined) this.next(i)
      else {
        try {
          this.next(i)
        } finally {
          this.installs.plan = undefined
        }
      }
      // A player who just learned the other seat's private choice cannot
      // rewind their pass alone and change their response knowing it.
      if (completingIntent) this.disclose()
    }
    if (
      this.current.phase === 'action' &&
      this.current.window === 'response' &&
      (key === 'hold' || key === 'windows' || key.startsWith('stop/response/'))
    )
      this.next(-1)
    // A trigger, payment, new choice or the owner's own decision ends the
    // shortcut. Keep it only while the opponent still holds priority.
    if (this.prepared && !control(key) && !this.prepared.followUp &&
        (!this.current.priority || this.current.side === this.prepared.side))
      this.prepared = undefined
    // Include every automatic continuation and every pick in a bundled
    // move. The server separately protects the other seat's decisions.
    this.reversible = !this.winner && barrier === this.disclosure
    this.transcript.endStep()
    if (!control(key) && this.wire?.legacy) delete this.wire.legacy
    this.generation++
    this.reissued = undefined
    if (deferredChoices.delete(this)) return 'deferred' as const
  }
  get actingSeat(): Side {
    return this.current.side
  }
  // Zero-based position within this turn's click actions or psi games.
  // A split priority window, pass or funding choice is still part of
  // the same play. Input generation tracks stale menus separately.
  get decisionNumber() {
    return (this.current.psiBid ? this.flags.psiGames : this.flags.actions) ?? 0
  }
  get preparedSide() { return this.prepared?.side }
  private withProjection<T>(read: (inputs: ProjectionInputs) => T, frame = false): T {
    const existing = projecting.get(this)
    if (existing) return read(existing)
    const corp = this.activeCards('corp'), runner = this.activeCards('runner')
    const both = this.active === 'corp' ? corp.concat(runner) : runner.concat(corp)
    // The actor and replay can request the same signed offer. Only reuse
    // the key for display in this frame. Submission still checks live terms.
    const keys: string[] | undefined = frame ? [] : undefined
    const inputs: ProjectionInputs = {
      active: { corp, runner, both },
      modifiers: both.filter(p => def(p).mod),
      key: keys ? i => keys[i] ??= this.wireKey(i) : i => this.wireKey(i),
    }
    projecting.set(this, inputs)
    try {
      return read(inputs)
    } finally {
      projecting.delete(this)
    }
  }
  project(viewer: Viewer, includeDeck = true, offerResponses = true): View {
    return this.withProjection(inputs => this.projectView(viewer, includeDeck, offerResponses, inputs))
  }
  private projectView(viewer: Viewer, includeDeck: boolean, offerResponses: boolean, inputs: ProjectionInputs): View {
    const d = this.current,
      side = viewer === 'spectator' ? 'runner' : viewer === 'omni' ? d.side : viewer,
      r = this.run
    const active = inputs.active.both
    const { face, pile, player, suppressed } = boardView(this, viewer, active)
    const choices = choiceView(this, viewer, active)
    const { log, logMessages, logCount, eventCount, events, boardReceipts, statChanges } = this.transcript.project(viewer)
    const resources = this.resources.project(viewer)
    const clickChanges = this.resources.clickChanges(viewer, !!statChanges)
    const advancements = this.resources.advancements(viewer)
    const cascades = this.cascades.project(viewer)
    if (!this.transcript.hasReceipts) {
      for (const entry of resources ?? []) delete entry.owner
      for (const entry of cascades ?? []) delete entry.owner
    }
    const responses = offerResponses && viewer === side ? this.responseOptions(side) : undefined
    // Only the interactive board offers a queued click after both players pass.
    const next = !this.headless && viewer === side ? this.nextClicks(side) : undefined
    const plan = offerResponses && viewer === side && d.side !== side ? this.preparation(side) : undefined
    const decision = viewer === 'spectator' ? { actions: [] } :
      decisionView(this, d, viewer, face, this.reveal, inputs.key)
    const turnPasses = viewer === side && !this.winner && this.turnPasses?.[side]
      ? sides.filter(owner => this.turnPasses?.[side]?.[owner]) : undefined
    if (viewer === side && side === d.side && this.canKeepTurnPass(d)) {
      const pass = decision.actions.find(a => a.kind === 'continue')
      if (pass) pass.keepTurnPass = true
    }
    if (viewer === side && side === d.side && r) {
      const shortcut = this.approachShortcut()
      if (shortcut) {
        const index = d.options.indexOf(shortcut.option)
        decision.actions[index].passOnApproach = true
      }
    }
    const view: View = {
      side,
      ...(!this.winner && intentView(this, d, viewer)),
      ...(turnPasses?.length && { turnPasses }),
      ...(responses && { responses: responses.map(o => publicAction(this, o, this.responseKey(side, o))) }),
      ...(next?.length && { nextActions: next.map(o => publicAction(this, o, this.clickKey(side, o))) }),
      ...(plan && { prepare: plan.prepare }),
      ...(plan?.prepared && { prepared: plan.prepared }),
      ...(d.window === 'response' && this.responseRequest && { responding: this.responseRequest.side }),
      ...(choices && { choices }),
      ...(this.transcript.hasReceipts && { receipts: true }),
      ...(resources ? { resources } : {}),
      ...(boardReceipts && { boardReceipts }),
      ...(statChanges && { statChanges }),
      ...(this.transcript.archivesRevealed && { archivesRevealed: this.transcript.archivesRevealed }),
      ...(clickChanges && { clickChanges }),
      ...(advancements ? { advancements } : {}),
      ...(cascades ? { cascades } : {}),
      ...(this.fatal && { flatline: this.flatline(viewer) }),
      ...(this.resultOrigin && { resultCause: projectOrigin(this.resultOrigin, viewer) }),
      ...(this.resultAction && { resultAction: this.resultAction }),
      ...(this.mission ? { mission: this.missionState } : {}),
      ...(this.objective?.side === viewer && this.objective.progress !== undefined && { puzzleCount: this.objective.progress }),
      ...(this.objective && this.objective.side !== viewer && viewer === d.side && d.window === 'approach-ice' &&
        r?.flags.puzzleApproach && { puzzleApproach: r.flags.puzzleApproach }),
      ...(this.heist ? { heist: this.heist.view(this, viewer === 'runner' || viewer === 'omni') } : {}),
      ...(this.agendaWin && { agendaWin: this.winningAgenda(viewer) }),
      ...(this.failedDraw ? { failedDraw: this.failedDraw } : {}),
      ...(includeDeck && viewer === side ? { decklist: this.lists[viewer] } : {}),
      ...(viewer === 'runner' && this.active === 'runner' && !this.heist && {
        centralRuns: centralIds.filter(id => this.flags['success:' + id]),
        ...(this.flags.success && { successfulRun: true as const }),
      }),
      ...(viewer === 'corp' && this.active === 'corp' && this.flags.lastSuccess && { lastSuccessfulRun: true as const }),
      turn: this.turn,
      active: this.active,
      decision: d.side,
      phase: d.earlyChoice && d.phase !== 'action' && viewer !== d.side && viewer !== 'omni' ? priorityPhase(d.window!) : d.phase,
      ...(viewer === 'runner' && this.installs.reviewPrograms && { reviewPrograms: true }),
      ...(viewer !== 'spectator' && {
        holding: this.holds[side],
        manualFunding: this.manualFunding[side],
        manualWindows: this.manualWindows[side],
        stops: { ...this.policies[side] },
        window: d.window,
      }),
      corp: player('corp'),
      runner: player('runner'),
      rig: pile(this.rig.filter((p) => !p.host)),
      servers: this.servers.map(({ id, label, ice, root }) => ({
        id,
        label,
        marked: !!this.flags['mark:' + id],
        ice: pile(ice),
        root: pile(root),
        ...(r?.persistent && lingeringUpgrades(r, id)),
      })),
      log, logMessages, logCount, eventCount, events,
      ...(d.psiBid && { psiBid: { ...d.psiBid } }),
      ...(d.traceBid && { traceBid: { ...d.traceBid } }),
      ...(this.incoming && !this.winner && { incomingDamage: this.incomingDamage(viewer) }),
      ...(this.winner ? { winner: this.winner, winCondition: this.winCondition, reason: this.reason } : {}),
      ...(r ? { run: runView(this, r, face) } : {}),
      reaction: reactionView(this, viewer, d),
      runSource: runSource(this, d),
      // Capture visibility at access time. A later trash or zone change
      // cannot widen the audience for a hidden R&D access.
      ...(this.accessing && (!this.accessing.audience || viewer === 'runner' || viewer === 'omni') &&
        { accessing: this.accessing.access }),
      ...decision,
      ...(side === 'runner' && decision.actions.some(a => a.archives) && { archivesQuote: this.archivesQuote() }),
    }
    if (!this.headless && viewer === side && !this.winner && this.serial)
      explainCardActions(this, view, d, active, suppressed)
    if (d.side === viewer && !view.reaction?.queued) {
      const groups = interchangeableSources(this, d, face, choices, view.actions)
      if (groups) view.interchangeable = groups
    }
    if (this.objective && (d.side === viewer || viewer === 'omni')) capturePuzzleChoices(this, d, view)
    return view
  }
  frame(offerResponses = true): Frame {
    return this.withProjection(() => ({
      // Seat setup already persists initial decklists once per match.
      corp: this.project('corp', false, offerResponses),
      runner: this.project('runner', false, offerResponses),
      omni: this.project('omni'),
      ...(this.spectators && { spectator: this.project('spectator') }),
      reversible: this.reversible,
    }), true)
  }
}
