import type { GainReceipt, EventRef, TrashReceipt } from './transcript.ts'
import type { LogOrigin } from './logOrigin.ts'
import type { Interruption } from './interruption.ts'
import { offer, type Offer } from './effects.ts'
import type { RegisteredDefinition } from './publicQuestion.ts'
import type { AccessHint } from './accessHints.ts'
import { opaque, cardName, english, labeled, msg, type Message } from './messages.ts'
import * as L from './logMessages.ts'
import type { Card, CardTitle } from '../catalog.ts'
import type { WinCondition } from '../outcomes.ts'
import type { BoardDetail, EffectType, Side, Action, CardAction, BreachReplacement, CascadeRow, DamageFormula, DamageType, SubEffect, PlayEvent, UnavailableAction, View } from '../types.ts'
import type { ChoiceWindow, NextEvent, Stop } from './timing.ts'
import type { TurnOrder } from './turnOrder.ts'
import type { Viewer } from './projection.ts'
import type { ChoiceTarget, RunChoice, TurnChoice } from './persistentChoices.ts'

// Off-turn preferences apply after the outstanding decision.
export type PendingTiming = {
  side: Side
  settings: Pick<View, 'holding' | 'reviewPrograms' | 'manualFunding' | 'manualWindows' | 'stops' | 'prepared'>
  forget?: Partial<Record<Side, Side[]>>
}

type Orientation = 'facedown' | 'faceup' | 'rezzed'

// Rez reveals a card until derez. An independent faceup state (e.g.
// Bangun's agendas) and a rez can never coexist on the same piece.
export class Piece {
  // Public action that put this copy into resolution. Moving it ends the link.
  declare playAction?: CardAction
  declare playEntry?: EventRef
  #orientation: Orientation
  uid: string
  id: string
  card: Card
  owner: Side
  zone: string
  server?: string
  host?: Piece
  counters: Record<string, number>
  installed: number
  marks: Record<string, number>

  constructor(fields: Pick<Piece, 'uid' | 'id' | 'card' | 'owner' | 'zone' | 'server' | 'host' | 'counters' | 'installed' | 'marks'>,
    orientation: Orientation = 'facedown') {
    this.#orientation = orientation
    this.uid = fields.uid
    this.id = fields.id
    this.card = fields.card
    this.owner = fields.owner
    this.zone = fields.zone
    this.server = fields.server
    this.host = fields.host
    this.counters = fields.counters
    this.installed = fields.installed
    this.marks = fields.marks
  }

  get faceup() { return this.#orientation === 'faceup' }
  set faceup(up: boolean) {
    if (this.rezzed) throw Error('Cannot turn a rezzed card faceup or facedown')
    this.#orientation = up ? 'faceup' : 'facedown'
  }

  get rezzed() { return this.#orientation === 'rezzed' }
  set rezzed(up: boolean) {
    if (up === this.rezzed) return
    if (this.faceup) throw Error('Cannot rez a faceup card')
    this.#orientation = up ? 'rezzed' : 'facedown'
    if (!up) this.rememberInstalled()
  }

  rememberInstalled() {
    if (this.#orientation === 'facedown' && this.owner === 'corp' && this.zone === 'installed' && this.server && !this.host)
      this.marks.runnerSeen = 1
  }

  // An effect can outlive a physical card's move. Snapshots retain the
  // old installation's marks and counters by reference.
  snapshot(changes?: Partial<Pick<Piece, 'marks' | 'host'>>): Piece {
    const copy = new Piece(changes ? { ...this, ...changes } : this, this.#orientation)
    if (copy.marks.resolving && this.playAction) copy.playAction = this.playAction
    if (copy.marks.resolving && this.playEntry) copy.playEntry = this.playEntry
    return copy
  }
}
export type CardContext = { g: Game; p: Piece }
export type ModifierObserver = (source: Piece, amount: number, label?: Message) => void
export type PlayerState = {
  identity: Piece
  hand: Piece[]
  deck: Piece[]
  discard: Piece[]
  scored: Piece[]
  other: Piece[]
  credits: number
  clicks: number
  tags: number
  badPub: number
  core: number
  points: number
  extraPoints: number
}
export type Site = { id: string; label: string; ice: Piece[]; root: Piece[] }
export type ReturnContext = 'privateSwap' | 'hqSwap' | 'hostedShuffle'
export type MoveContext = ReturnContext | 'draw' | 'trash' | 'shuffle'
export type ShuffleBatch = { from: 'hand' | 'discard'; count: number }
export type RevealOptions = { by?: Piece; capitalized?: boolean; hideOrigin?: boolean }
export type LookOptions = { side?: Side; text?: L.StructuredLog; revealed?: true }
export type CostReason = 'removeTag' | 'trash' | 'expend' | 'avoidTag' | 'avoidCore' | 'giveTags' | 'removeClick' | 'gainClick' | 'shuffle'
export type FundingOptions =
  | { purpose?: 'cost'; clicks?: number; reason?: CostReason; receipt?: 'included' }
  | { purpose: 'ability' | 'stealth'; target: Piece; reason?: { strength: number }; receipt?: 'included' }
  | { purpose: 'install' | 'rez' | 'play' | 'trash'; target: Piece }
  | { purpose: 'psi' | 'trace' }
export type Subroutine = { label: string; labelMessage?: Message; native?: boolean; origin?: 'run' | 'before' | 'warden'; effect: Effect }
export type EncounterSub = Subroutine & {
  broken: boolean
  fired: boolean
  by?: Piece
  // Once broken or resolved, a row retains the instruction seen then.
  settled?: { replacement?: Subroutine; noEnd?: number }
}
export type RunPhase =
  | 'initiation' | 'approach-ice' | 'encounter-ice' | 'movement'
  | 'approach-server' | 'success' | 'breach' | 'access' | 'run-end'
// A supplied list or true executes an automatic break. Manual targeting
// defaults to at least one row, unless the instruction specifies otherwise.
export type ManualBreak = 'exact' | 'optional'
export type BreakTargets = true | Run['subs'] | ManualBreak

export type Run = {
  declarations?: RunChoice[]
  gainedSubs?: Record<string, Subroutine[]>
  beforeSubs?: Subroutine[]
  deferred?: Piece[]
  // Snapshots of trashed cards whose listed abilities last for this run.
  persistent?: Piece[]
  freeStealTitles?: Set<string>
  protectedTitles?: Map<string, string>
  protectedAccess?: { card: Piece; source: string }
  // A granted encounter ability can have a declared public target.
  encounterInstruction?: { index: number; sub: Subroutine }
  // Public ice whose effect prevents steals and trashes for the run.
  accessLock?: string
  server: string
  phase: RunPhase
  position: number
  // Movement keeps the old position until the Runner continues inward.
  // A forced encounter can replace phase and ice while still at this gap.
  pastIce?: { uid: string; bypassed: boolean }
  // Legacy saves kept private intent on the run. Promoted on load.
  earlyChoice?: {
    state: 'queued' | 'interrupted'
    source: Piece
    side: Side
    choice: string
    quote: string
    toll?: number
    interruptedBy?: Piece
  }
  movementChoice?: View['movementChoice']
  ice?: Piece
  replacementIce?: Piece
  // Zone changes replace marks. Only the same installation counts on a retry.
  lastEncountered?: Piece['marks']
  subs: EncounterSub[]
  successful: boolean
  ended: boolean
  wouldEnd?: { source?: Piece; action?: CardAction; row?: CascadeRow }
  preventEnd?: string // Public print that prevented this attempt
  accessed: number
  stolen: number
  extra: number
  credits: number
  boosts: Record<string, number>
  flags: Record<string, number>
  source?: Piece
  publicSource?: View['runSource']
  startEntry?: EventRef
  playEntry?: EventRef
  action?: CardAction
  noSuccessAction?: CardAction
  noSuccessEntry?: EventRef
  replacement?: BreachReplacement
}
export type PriorityIntent =
  | { window: 'movement'; side: 'runner' } & NonNullable<View['movementChoice']>
  | {
    window: ChoiceWindow
    event: NextEvent
    key: string
    changed?: true
    state: 'queued' | 'interrupted'
    side: Side
    source: Piece
    choice: string | number
    answer: Message
    quote: string
    prompt?: Message
    amount?: number
    interruptedBy?: Piece
  }

export type Flow<T = void> = Generator<Decision, T, number>
// Waive the credit cost while keeping any additional rez cost.
export const waiveRezCredits = 999
export type RezPayment =
  | { kind: 'bad-publicity' | 'remove-tag' }
  | { kind: 'derez' | 'forfeit' | 'trash'; card: Piece }
  | { kind: 'reveal-trash'; cards: Piece[] }
export type TrashActor = Side | 'game' | ((card: Piece) => Side | 'game')
// An absent question is meaningful during priority windows. If an
// instruction is present its structured form must travel with it.
export type Decision = ({ prompt: string; promptMessage: Message } | { prompt?: never; promptMessage?: never }) &
  ({ pickHint: string; pickHintMessage: Message } | { pickHint?: never; pickHintMessage?: never }) & {
  earlyChoice?: NextEvent
  // Once the other seat has passed, another pass will close this window.
  priority?: 'first' | 'last'
  // Effective timing for card rules. The recorded window can stay open
  // after displacement or contain both a click and paid abilities.
  cardWindow?: CardWindow
  // Only sibling order prompts share this plan.
  turnOrder?: TurnOrder
  // Private to the order picker. A source responding to itself may be distinct.
  orderSubject?: Piece
  side: Side
  options: Option[]
  prohibitedRuns?: View['prohibitedRuns']
  focus?: Piece
  pickSteps?: View['pickSteps']
  naming?: View['naming']
  programInstall?: View['programInstall']
  reviewTarget?: boolean
  // A rule explicitly grants the deciding seat private knowledge of these cards.
  inspect?: boolean
  priorAccess?: View['priorAccess']
  blockedAccess?: UnavailableAction[]
  pause?: { reason: NonNullable<View['pause']>['reason']; option?: Option }
  pickGroup?: View['pickGroup']
  pickProgress?: View['pickProgress']
  effectChoices?: View['effectChoices']
  splitEffects?: View['splitEffects']
  splitGroupA?: View['splitGroupA']
  // Set only while taking an answer to a two-group offer.
  reverseGroups?: true
  funding?: View['funding']
  traceBid?: View['traceBid']
  psiBid?: View['psiBid']
  phase: string
  window?: import('./timing.ts').Stop
}
export type ChoiceContext = Pick<Decision, 'traceBid' | 'psiBid' | 'funding' | 'splitEffects' | 'splitGroupA'>
// Server-only reference to the exact copy that offered a paid ability.
export const sourcePiece = Symbol('sourcePiece')
// Private rule identity, stripped alongside sourcePiece during projection.
export const choiceValue = Symbol('choiceValue')
export const grantedAbility = Symbol('grantedAbility')
// Naming a public design is a rule distinction. A card-pick tile can
// represent either a design or a specific copy and is purely visual.
export const publicDesign = Symbol('publicDesign')
// Human-readable menu text travels separately from the stable rule value.
// The decimal string is the rule identity. Keep the numeric
// amount available in the deciding player's menu even if the label changes.
export const amounts = (max: number, unit = '') =>
  Array.from({ length: max + 1 }, (_, n) => ({ value: String(n), ...labeled(msg('{0}', opaque(n + unit))), mode: n }))

export type RuleChoice = {
  value: string | number
  label: string
  labelMessage: Message
} & Pick<Action, 'message' | 'mode' | 'amountOffer' | 'creditCost' | 'clickCost' | 'subEffect' | 'terms' | 'protectSub'>
export type Option = Omit<Action, 'key'> & {
  labelMessage: Message
  exec?: () => Flow
  breakSelected?: (subs: number[]) => Flow
  [sourcePiece]?: Piece
  [choiceValue]?: string | number
  [grantedAbility]?: { value: string; mode?: string | number }
  [publicDesign]?: string
}
// A completed click action can matter even after the same offer disappears.
// Keep its printed mode with the rule, independent of targets or eligibility.
export type TurnAction = { side: Side; mode?: string | number; label?: Message; help?: Message[] }
export type PrintedAction = Omit<TurnAction, 'side'> & { side?: Side | 'both' }
export type OfferAbility = (g: Game, p: Piece, side: Side, phase: string) => Option[]

// The recipient remains the actor, but the granting copy distinguishes
// otherwise identical abilities. Keep the original mode for resolution.
export function grantAbility(g: Game, grantor: Piece, o: Option, kind: 'ability' | 'pump' | 'interface' = 'ability'): Option {
  const mode = o[choiceValue]
  const value = JSON.stringify(['grant', grantor.uid, kind, mode])
  return { ...o, [grantedAbility]: { value, mode }, [choiceValue]: (g.cardPoolVersion ?? 4) < 5 ? mode : value }
}
export type CardWindow = { phase: string; rez?: boolean; score?: boolean }
export type ModeRestriction = (mode?: string | number, kind?: UnavailableAction['kind']) => Message | undefined
export type Abilities = OfferAbility & {
  /** Number of independent printed abilities behind abilityOrder. */
  abilityCount?: number
  turnActions?: PrintedAction[]
  unavailable: (g: Game, p: Piece, side: Side, phase: string, restrict?: ModeRestriction) => UnavailableAction[]
}

export function combineAbilities(...offers: Abilities[]): Abilities {
  const ordered = <T>(read: (offer: Abilities) => T[]) =>
    offers.flatMap((offer, abilityOrder) => read(offer).map(row => ({ ...row, abilityOrder })))
  const combined: OfferAbility = (...args) => ordered(offer => offer(...args))
  const unavailable: Abilities['unavailable'] = (...args) => ordered(offer => offer.unavailable(...args))
  const turnActions = offers.flatMap(offer => offer.turnActions ?? [])
  return Object.assign(combined, { unavailable, turnActions, abilityCount: offers.length })
}

// Some historical abilities were released without distinct choice values.
// A previously unambiguous lone offer must still accept its signed answer.
// Only use this for modes which had no rule value before pool 5.
export function historicalModes(...offers: Abilities[]): Abilities {
  const combined = combineAbilities(...offers)
  const compatible: OfferAbility = (g, p, side, phase) => {
    const options = combined(g, p, side, phase)
    if ((g.cardPoolVersion ?? 4) < 5 && options.length === 1) {
      const [option] = options
      if (option.abilityMode && option[choiceValue] === option.abilityMode) delete option[choiceValue]
    }
    return options
  }
  return Object.assign(compatible, combined)
}

export function abilityMode(mode: string, offer: Abilities): Abilities {
  const key = (part?: string | number) => part === undefined ? mode : mode + '/' + part
  const named: OfferAbility = (...args) =>
    offer(...args).map((a) => ({
      ...a,
      // Only the static mode is visible. A nested choice may contain
      // private information and stays in the server-only identity.
      abilityMode: mode,
      singleClick: undefined,
      [choiceValue]: key(a[choiceValue]),
    }))
  const turnActions = offer.turnActions?.map(a => ({ ...a, mode: key(a.mode) }))
  const unavailable: Abilities['unavailable'] = (g, p, side, phase, restrict) =>
    offer.unavailable(g, p, side, phase, restrict && ((part, kind) => restrict(key(part), kind)))
      .map(row => ({ ...row, abilityMode: mode }))
  return Object.assign(named, { unavailable, turnActions })
}
export type SmartContext = {
  game: Game
  source: Piece
  option: Option
  window: Stop
  /** Priority returned after the opponent acted in this window. */
  afterOpponent?: boolean
}
// Keep canonical text available to automation and replay comparisons. Player
// interfaces use the structured messages, including nested private card names.
export function promptFields(message: Message) {
  return { prompt: english(message), promptMessage: message }
}

export function hintFields(message?: Message) {
  return message ? { pickHint: english(message), pickHintMessage: message } : {}
}

export type Question = Message | {
  prompt: Message
  yes?: Message
  yesTerms?: Action['terms']
  no?: Message
  /** Identifies equivalent opportunities within one automatic break, scoped to the source card. */
  repeatDuringBreak?: string
  paidSubCost?: number
}
export type PickDetails = {
  // Share one group only across an uninterrupted selection of cards.
  group?: View['pickGroup']
  steps?: View['pickSteps']
  verb?: string
  gain?: number | 'printedCost'
  visibleVerb?: 'returnCost' | 'limitCost' | 'trashOrReveal' | { hostFor: Piece; discount: number }
  hint?: Message
  // Keep the decline choice visible with this hint if the pool is empty.
  emptyHint?: Message
  declineLabel?: string | Message
  purpose?: Action['pickPurpose']
  installDiscount?: number
  installHost?: (incoming: Piece) => Piece | undefined
  // Show the target and its consequences even if it is the only free choice.
  reviewTarget?: boolean
  // A rule explicitly grants the deciding seat private knowledge of these cards.
  inspect?: boolean
  // The action on the host already named the only card and its price.
  installQuoted?: boolean
  server?: string
  inwardFrom?: string
  progress?: View['pickProgress']
  fromTop?: Piece[]
  discardCount?: number
}
// A revealed copy keeps its UID private so the seat can't track a later
// facedown install. Name-a-card menus use catalogue IDs instead.
export function choosePrints(
  side: Side,
  prompt: Message,
  prints: (Card | Piece)[],
  focus?: Piece,
  alternative?: Message,
  details?: Pick<PickDetails, 'fromTop' | 'progress' | 'group' | 'steps' | 'hint'>,
): Offer<number> {
  return offer(() => choosePrint.open({ side, prompt, prints, focus, alternative, details }), i => i)
}

export const choosePrint = { open:
  ({ side, prompt, prints, focus, alternative, details }: {
    side: Side; prompt: Message; prints: (Card | Piece)[]; focus?: Piece; alternative?: Message
    details?: Pick<PickDetails, 'fromTop' | 'progress' | 'group' | 'steps' | 'hint'>
  }): Decision => {
    const options: Option[] = prints.map((print) => {
      const { id } = print
      const option: Option = { kind: 'choice', ...labeled(cardName(print)), id, cardPick: true, [choiceValue]: 'uid' in print ? print.uid : id }
      if ('uid' in print) {
        if (details?.fromTop?.includes(print)) option.deckPosition = details.fromTop.indexOf(print) + 1
        else if (!details?.fromTop && !details?.group && (print.zone === 'hand' || print.zone === 'deck'))
          option.pickByTitle = true
      } else option[publicDesign] = id
      return option
    })
    if (alternative) options.push({ kind: 'choice', ...labeled(alternative), mode: 'decline', [choiceValue]: 'decline' })
    return {
      side, phase: 'choice', ...promptFields(prompt), focus, options,
      pickGroup: details?.group, ...hintFields(details?.hint), pickSteps: details?.steps, pickProgress: details?.progress,
    }
  } }
// Hints affect ordering only. The matched effect always resolves normally.
// See cards/README.md for the guarantees required by each classification.
export type OrderClass =
  | { income: number }
  | 'inert' | 'unavailable' | 'dormant' | 'noTargets' | 'fixed' | 'recover' | 'soloChoice'
  | 'mark' | 'runnerDraw' | 'optionalCorpDraw' | 'finalPayout' | 'assignment' | 'moveGrid'
  | 'revealRD' | 'corpDraw'
export type OrderHint = OrderClass | ((g: Game, p: Piece, target?: Piece) => OrderClass | undefined)
export type RunEventCost = { event: Piece; cost: number; blanksIdentities?: boolean }
export type Effect = {
  (g: Game, p: Piece, target?: Piece): Flow
  // Opt in only for fixed, target-independent optional counter placements.
  repeatCounters?: (g: Game, p: Piece, copies: number) => Flow
  order?: OrderHint
  subEffect?: SubEffect
  // The installed arrow owns any special restrictions on its interruption.
  during?: (child: Interruption, ice: Piece) => boolean
  // Affordable server drops or a warning when none are affordable.
  // A deliberate action can warn without offering destination shortcuts.
  runQuote?: (g: Game, clicks: number, play?: RunEventCost) =>
    { runTargets: string[]; playWarningMessage?: Message } | undefined
}
// A wrapper changes execution while preserving the effect's printed
// restrictions and public hints. Never mutate a shared declaration.
export function wrapEffect(effect: Effect, run: Effect = (g, p, target) => effect(g, p, target)) {
  return Object.assign(run, effect)
}
export function orderAs(order: OrderHint, effect: Effect): Effect {
  return Object.assign(wrapEffect(effect), { order })
}
// An optional instruction can become usable during the same reaction window.
// Leave it pending until then. Its controller can still decline it later.
export function optionalWhen(ready: (g: Game, p: Piece, target?: Piece) => boolean, effect: Effect): Effect {
  return orderAs(
    (g, p, target) => ready(g, p, target) ? undefined : 'unavailable',
    function* (g, p, target) {
      if (ready(g, p, target)) yield* effect(g, p, target)
    },
  )
}
export type Value = (g: Game, p: Piece, target?: Piece) => number
// A mandatory replacement with no breach or single access suppresses the
// ordinary breach altogether. Only consult public facts before resolution.
export type BreachPreview = {
  from?: 'archives' | 'hq' | 'rd'
  breach?: string
  single?: 'otherRoot' | 'rd'
  canAccess?: (g: Game) => boolean
  revealsPile?: true
}
// Limits describe one opportunity each. Read the occurrence or use stamp
// directly from the rule, even when the player passed on a first-time effect.
type LimitState = boolean | number | undefined
export type AbilityLimit = {
  label: string
  stamp?: string
  spent: (g: Game, p: Piece) => LimitState
  applies?: (g: Game, p: Piece, viewer: Viewer) => LimitState
}
// Public, serializable facts shared with browser hints. Conditions that
// depend on a position are evaluated from the deciding seat's view.
export type BreakDiscount = {
  kind: 'weaken' | 'break'
  amount: number
  counter?: 'virus' | 'power'
  cost?: number
  target?: 'host' | 'marked'
  afterBreak?: true
  onEncounter?: true
  /** Strength gained per card trashed from the grip. */
  gripPump?: number
}
export type CardHints = {
  /** Shuffle the grip and heap into the stack, remove the top cards, then draw. */
  resetStack?: { draw: number; remove?: number }
  /** Recover any event from the heap or play it through a click ability. */
  heapEvent?: { toGrip: true } | { replayClicks: number }
  locksHeap?: true
  /** A remote run must follow a central run in the same turn, successful or not. */
  requiresCentralRun?: true
  /** Search the deck and add one matching card to hand. Ability costs exclude counters checked by the menu. */
  searchToHand?: { type?: string; subtype?: string; ability?: { clicks: number; credits: number; counter?: string } }
  /** What a different bid buys, before paying for either secret bid. */
  psi?: 'endRun' | 'accessOnlySource' | 'repeatIce' | 'forceEncounter' | 'coreInsteadOfNet'
  /** Payoff for the first core damage this turn, if the Runner survives. */
  firstCore?: { draw: number; sabotage: number }
  /** Where a yes/no run offer can go after resolving the preceding effect. */
  optionalRun?: 'mark' | 'any' | 'hq'
  /** Only for the marked yes/no prompt, where focus is the effect's source. */
  optional?:
    | { kind: 'tag'; benefit: 'access' | 'badPub' }
    | { kind: 'avoidTag'; credits: number }
    | { kind: 'upkeep'; cost: 'grip' | 'credit' | 'tag'; threshold: number; atStart: number }
    | { kind: 'millToDraw'; mill: number }
    | { kind: 'bypass'; cost: 'trash' | 'power' | 'perSub' | { clicks: number } | { credits: number } }
    | { kind: 'rezIce'; count: number }
    | { kind: 'drain'; amount: number }
    | { kind: 'sharedIncome'; amount: number }
    | { kind: 'terminalTags'; base: number; extra: number; cost: number }
    | { kind: 'ambush'; cost: number; tags?: number; base?: number; perAdvancement?: true; core?: true; net?: true; preventWithClicks?: true }
  access?: AccessHint
  /** Unrestricted server choice. Success income can pay steal costs, end income cannot. */
  runIncome?: { funding?: number; success?: number; after?: number; perIce?: number }
  /** An installed run ability that breaches HQ or R&D through another central. */
  alternateAccess?: { from: 'archives' | 'hq'; breach: 'rd' | 'hq'; bonus: number; threat?: number; clicks: number; tags?: number }
  /** Inspect up to this many cards from R&D for matching positive install costs, then access one. */
  matchCostLimit?: number
  allCentrals?: 'access' | 'trash' | 'reward'
  /** Tags delivered outside the printed ice subroutines. */
  runTag?: 'rez' | 'encounter' | 'passWithoutDecoder'
  /** Encounter adds one end-the-run subroutine per tag at this threat level. */
  stopPerTagAtThreat?: number
  spendTagToStopOtherServer?: true
  /** Gain one click on this occurrence of the same action in a turn. */
  repeatClick?: number
  /** Optional single draw before the mandatory draw, with no other benefit attached. */
  optionalStartDraw?: true | 'afterOrder'
  /** A standalone draw with a fixed number of cards. */
  optionalDraw?: number
  /** The identity can spend a power counter to install from the top of R&D. */
  installFromTop?: true
  /** This effect sees an ordered prefix of R&D. A search or a random reveal does not. */
  rdTop?: 'look' | 'trashOne' | 'order'
  /** A click ability breaches this pile directly when offered. */
  clickBreach?: 'rd'
  /** Credits paid for correctly predicting the top card's type. */
  predictRDType?: number
  /** Places extra advancement if no card was installed from HQ. */
  bonusOutsideHQ?: true
  /** After drawing up to N, add an agenda from HQ worth at most this many points. */
  drawForAgenda?: number
  /** Optional start-of-turn filter that trashes the rest of the inspected cards. */
  optionalStartFilter?: { look: number; keep: number }
  /** Install with counters, either seeding Archives first or creating separate new remotes. */
  advancedInstall?:
    | { from: 'archives'; counters: number; trashFromHQ: true }
    | { from: 'hq'; counters: number; newRemotes: number; delayed: true }
  /** Optional reward for revealing this agenda when installed from outside HQ. */
  outsideHQBonus?: { counters: number; credits: number }
  /** Remove this asset to recycle up to this many facedown agendas, advancing once per agenda. */
  recycleAdvance?: number
  /** A clickless Archives rescue with a mandatory draw on rez. */
  recycleArchives?: { count: number; drawOnRez: number }
  /** On scoring, trash cards from HQ before recycling up to this many from Archives. */
  trashThenRecycle?: number
  /** Variable advancement based on the Runner's visible state. */
  advancement?: 'grip' | 'discountPerTag'
  /** Public prevention pool. Mixed prevention may also cover net or core. */
  meatShield?: { amount: number | 'power' | 'all'; once?: true; mixed?: true }
  scoredMeatBonus?: number
  /** Damage while tagged. Per-tag effects cap at max. Omit type if the hit depends on a later choice. */
  tagDamage?: { max: number; minimum?: number; perTag?: true; multiplier?: number; spendsTag?: true; onScore?: true; type?: DamageType }
  /** Fixed hit from playing an operation or spending a click on an installed or scored card. */
  directDamage?: { base: number; type: DamageType; requiresTag?: true; repeatable?: true }
  /** Tags from playing or scoring this card, or from spending a power counter. */
  giveTags?: { base: number; power?: true; trace?: number; requiresTag?: true; ifUntagged?: true }
  /** Credits to avoid a tag from an operation enabled by a successful run. */
  avoidSuccessTag?: number
  /** Damage after a successful run, once either side reaches the threat threshold. */
  successDamage?: { threat: number; damage: number; preventCost: number }
  /** Damage on scoring, or from an asset on the first score or steal each turn. */
  scoreDamage?: { base: number; perRunnerCopy?: true; type?: DamageType }
  scoreTrashInstalled?: true
  firstAgendaDamage?: { base: number; maxPower: number; turnEndPower?: number }
  /** Extra basic tag-removal cost from the front of the Corp identity. */
  tagRemovalTax?: number
  /** One installed use removes one tag. Gains are net of the activation click. */
  clearTag?: 'startPower' | { clicks: number; credits: number }
  preventRunNetWithPower?: true
  playsTagged?: true
  /** Required target of a tag payoff, checked against the public board. */
  tagTarget?: 'hardwareOrProgram' | 'resource' | 'ice' | 'stolenAgenda' | 'advanceAgenda'
  /** Cards drawn when trashed from the grip, or extra cards on the first basic draw. */
  drawOnGripTrash?: number
  extraBasicDraw?: number
  /** Cards drawn by a single-click activated ability. */
  clickDraw?: number
  /** Cards drawn on the first successful run of the turn. */
  firstSuccessDraw?: number
  /** Possible refill, e.g. when the opponent chooses the payout. */
  possibleDraw?: number
  /** This identity can draw after a credit-gaining operation. */
  drawsOnIncome?: true
  /** Draw one card for each click left after playing this event. */
  drawRemainingClicks?: true
  /** Clicks gained on resolution, before subtracting the cost to play. */
  gainClicks?: number | 'stolenAgendas'
  /** Single-target potential of an operation that places counters. */
  placeCounters?: { amount: number | 'payUpToTags'; olderTarget?: true }
  /** Reduction of advancement requirements in this server while rezzed. */
  localScoreDiscount?: number
  /** Extra point per complete batch above the printed requirement. */
  overadvancePoints?: number
  /** A tagged Runner loses the credits in their pool. */
  drainTaggedCredits?: true
  /** Forfeit one scored agenda, then replay another's when-scored ability. */
  forfeitReplayScore?: true
  /** Base strength of a trace that gives one tag per point of winning margin. */
  traceMarginTags?: number
  /** Effect of spending one scored agenda counter. */
  agendaAction?: { advance?: number; olderTarget?: true; clicks?: number; locksAdvance?: true; once?: true }
  /** Pool income, draws or clicks from one installed card's activation. */
  economyAction?: {
    clicks: number; credits: number; draw?: number; gainClicks?: number; mode?: string
    /** Limit the payout to stored credits, or add all stored credits to the payout. */
    fromCounters?: true; takeAll?: true; storesOnInstall?: number
    repeat?: true; trash?: true
  }
  /** Immediate payout before any optional run. The extra click is lost only if still available. */
  refill?: { credits?: number; draw?: number; loseClick?: boolean }
  /** Even an ordinary basic draw closes this card's play window. */
  firstAction?: true
  /** At hand-size discard, install one of these types at normal cost. */
  discardInstall?: readonly string[]
  /** Extra clicks on future turns, paid for with core damage on install. */
  extraClicks?: { clicks: number; coreDamage: number }
  /** This copy discounts the first program installed on each player's turn. */
  firstProgramDiscount?: number
  /** One click stores programs from the grip. Install one per turn at normal cost. */
  batchPrograms?: true
  /** Host one card to draw one. Trash to shuffle the stored cards back. */
  hostDrawLimit?: number
  /** Power counters that can be cashed out without a click on the Runner's turn. */
  powerIncome?: { initial: number; gain: number }
  /** Credits paid from hosted credits before the first click. */
  startPayout?: number
  /** The Runner can spend clicks instead of credits to pass this upgrade. */
  approachToll?: { credits: number; clicks: number }
  /** Once a turn, end the run by trashing a rezzed card of this subtype here. */
  trashToStop?: string
  /** Pay this many cards from grip instead of the printed access trash cost. */
  trashWithGrip?: number
  /** Search for a breaker, with an immediate install after a successful run. */
  findBreaker?: true
  /** Immediate core damage and a permanent hand-size increase on install. */
  selfCore?: number
  handLimit?: number
  handSizeFromCredits?: true
  coreStrength?: true
  /** Ambush before a steal, or a trigger after a nonwinning steal. */
  accessDamage?: { base: number; cost: number; installedOnly?: true; perAdvancement?: true; core?: true }
  millOnNetDamage?: number
  /** Repeatable effects while the asset is active. */
  turnStartNetIfOpen?: number
  netOnCorpTrash?: number
  shuffleArchivesAtStart?: true
  runnerDrawCap?: number
  stealDamage?: { base: number; perCorpCopy?: true }
  /** On every nonwinning steal, pay both costs or suffer core damage. */
  eachSteal?: { core: number; credits: number; clicks: number }
  /** Printed costs paid before a steal, including a winning one. */
  stealCost?: { credits?: number; clicks?: number; trashProgram?: true }
  /** Host an accessed agenda in an empty slot, then spend clicks to score it without stealing. */
  hostInsteadOfSteal?: { clicks: number }
  /** An uninstalled copy can only be stolen after matching a psi bid. */
  psiToStealUninstalled?: true
  discount?: BreakDiscount
  /** Trade a program for one in the heap at this install discount. */
  heapSwapDiscount?: number
  /** Trash this program to search the stack, then pay the install cost. */
  stackSearchCost?: number
  fracterOnly?: true
  untrashable?: true
  /** Active in the rig, as the current run source or rezzed in this server. */
  iceRezModifier?: { amount: number; subtype?: string }
  /** Normal rez also costs one scored agenda. A free rez can bypass this. */
  forfeitToRez?: true
  noForfeit?: true
  /** Normal rez requires derezzing an ice of this subtype. */
  derezToRez?: string
  purgeOnRez?: true
  bypassDuringRun?: 'firstEncounter' | 'innermost'
  /** Operation pays the size of the Runner's grip. */
  incomeFromGrip?: true
  /** Virus counters that change value before the Runner's first click. */
  virus?: { growth?: number; cashPerCounter?: number; derezAt?: number; weakensIce?: true; drawCost?: number }
  /** These effects fire only on a full purge, even with no counters. */
  onPurge?: { firstGain: number } | { trashHQ: number } | { trashBypass: true }
  clearVirusTarget?: true
  bypassIce?: { powerLimit: number; removeAtThreat: number }
  scoreAsAgenda?: number
  /** Operation scales with each remote with both ice and a card in its root. */
  protectedRemotePayoff?: 'economy' | 'advancement'
  deferredIncome?: true
  stolenPoints?: { adjustment?: number; delayedOutsideArchives?: true }
}

// These terms belong to the printed ability. Both fresh play and a
// restored transaction consult the same definition, including copies.
export type TraceRule = { consequenceMessage: Message; success: Effect; failure?: Effect; margin?: true; repeatAt?: number }
export type CardModes = {
  event: 'play' | 'turnStart' | 'install' | 'success' | 'tag'
  build: (g: Game, p: Piece) => Record<string, {
    label: string; labelMessage: Message; terms?: Action['terms']; effect: Effect; warning?: () => Message | undefined
    during?: (child: Interruption) => boolean
  }>
  first?: (count: number) => Message
  optional?: (count: number) => boolean
  repeatAfterFirst?: (g: Game, p: Piece) => number
}

export type StackSearch = { g: Game; p?: Piece; t?: Piece; old?: Piece; type?: string; n?: number; stack?: boolean }
export type Definition = {
  requiresFreeAccessTrash?: (g: Game, p: Piece, target: Piece) => boolean
  tracksCentralTrash?: true
  legacySelectionPool?: (selection?: Readonly<Record<string, unknown>>) => number | undefined
  resumeStackSearch?: (data: StackSearch) => Flow
  tracksGripPrograms?: true
  replacesFromGrip?: true
  variableInstall?: { heading: Message; zero?: Message; suggested?: (g: Game, max: number) => number }
  poolEmptyReward?: number
  corpLossReward?: number
  protectHardwareFor?: number
  tracksBasicDraw?: boolean
  protectResourceByTrashingSelf?: boolean
  protectRigByTrashingSelf?: boolean
  protectRigFromGrip?: true
  grantHost?: Definition['abilities']
  /** Restore the deck face when this reverse leaves play. */
  front?: string
  tracksRunClickLoss?: true
  replacesForfeit?: true
  inactiveTriggers?: Partial<Record<'hand' | 'deck' | 'installed', string[]>>
  tracksRezTurn?: true
  tracksDamagePoints?: true
  tracksMeatDamage?: true
  /** Printed characteristics still apply if the identity's text is blank. */
  reverseIdentity?: { link: number; subtypes: string[] }
  // A printed ability can mandate its own progress before delegating
  // the final part of its text to a shared operation.
  interrupted?: (source: Piece, child: Interruption) => boolean
  psi?: { match: Message; differ: Message; resolve: (source: CardContext, different: boolean) => Flow }
  traces?: Partial<Record<number | 'play', TraceRule>>
  modes?: CardModes
  ambush?: Effect
  trashHQ?: Effect
  paidIdentity?: { face: number; effect: Effect }
  ai?: CardHints
  // Possible benefits inside an ability or continuation. For ranking only.
  // Each flag is independent, even when the player must choose between them.
  runnerPayoff?: { draw?: boolean; credits?: boolean }
  // Static, public reminders for both seats. For a chosen server, slot 0
  // of the trigger takes its public name once the choice is visible.
  lockdown?: { scope: 'all' | 'protected' | 'chosen' | 'none'; trigger: Message; warning: Message }
  turnLimits?: AbilityLimit[]
  runLimits?: AbilityLimit[]
  // Identities that count the first matching occurrence with a use stamp
  // must also count it when their text is blank.
  firstTrigger?: string
  // The current declaration of an active card. Effects that survive losing
  // the source use runChoice or turnChoice at resolution instead.
  choice?: (g: Game, p: Piece) => ChoiceTarget | undefined
  // Only a chosen ice needs a board reminder. Automatic run-long
  // strength gains still retain their public source for break checks.
  strengthReminder?: Message
  // The subtype and public reminder of a lasting lock on ice abilities.
  iceAbilityLock?: { subtype: string; effect: Message; label: Message }
  // Alternative named triggers when one copy has independent start abilities.
  splitTurnStart?: (g: Game, p: Piece) => string[] | undefined
  // Optional concise consequences for the deciding seat's order menu.
  orderText?: Record<string, Message | ((g: Game, p: Piece) => Message)>
  // Only consulted for legal plays. A false result never removes the play.
  smartStop?: (ctx: SmartContext) => boolean
  // A public source with a private target needs the same window even if
  // no legal activation can be generated. Inspect public facts only.
  smartBluff?: (g: Game, source: Piece, window: Stop) => boolean
  // A facedown card can matter outside the ordinary public rez stops.
  // Its active paid abilities may have quite different timing.
  smartRez?: (ctx: SmartContext) => boolean
  // Public cover for an unidentified slot. Never consult its identity.
  // The ice passed to useful() is always rezzed.
  rezBluff?: {
    beforeApproach?: true
    beforeSteal?: true
    purge?: true
    atIce?: { from: 'ice' | 'root' | 'remote'; useful: (g: Game, ice: Piece) => boolean }
    afterDiscard?: (g: Game) => boolean
  }
  purgeBefore?: Partial<Record<'response' | 'start-window', (g: Game, source: Piece) => boolean>>
  // A paid ability can bring another rez within reach in the same window.
  fundsRez?: true
  onSmartPass?: (ctx: SmartContext) => void
  // A deliberate post-discard pass can cover this same mode before the
  // Corp's first action, provided the public situation stays the same.
  carryFromDiscard?: (option: Option) => boolean
  carryFromStart?: true
  // A blind install from the top, a stack search or public install targets.
  responseInstall?: 'top' | 'search' | ((g: Game, source: Piece) => { targets: Piece[]; costWaived?: boolean })
  // A discount can change across turns without changing any eligible card.
  installCostResets?: (g: Game, source: Piece) => boolean
  // A public click demand can make this the last chance to use False Lead.
  demandsRunnerClicks?: (g: Game, source: Piece) => boolean
  approachToll?: (g: Game, source: Piece) => number
  approachCost?: { cards: number; credits: number }
  approachTargets?: (g: Game, source: Piece) => string[] | undefined
  breachPreview?: BreachPreview
  // Settle delayed effects recorded by the breach, even if their source left play.
  settleBreach?: (g: Game, run: Run, server: string) => void
  followUpBreach?: (g: Game, approach: string) => 'hq' | 'rd' | undefined
  tagsBeforeAccess?: (success?: string) => boolean
  // Preview delayed HQ and R&D bonuses without consuming triggers or counters.
  accessBonus?: (g: Game, source: Piece, path: {
    server: string; success?: string; followUp: boolean; tagged: boolean
  }) => number | { cards: number; cost: number }
  extraOnMultiAccess?: boolean
  // Public changes that make one more advancement, charge or draw urgent.
  boostsAdvancedIce?: (source: Piece, ice: Piece) => boolean
  chargeBefore?: (g: Game, source: Piece, window: 'start-window' | 'approach-ice') => boolean
  threatensTurnStartDamage?: (g: Game, source: Piece) => boolean
  usesAdvancementsAtTurnStart?: boolean
  changesTurnStartAdvancements?: (g: Game, source: Piece, target: Piece) => boolean
  readsStackAtTurnStart?: (g: Game, source: Piece) => boolean
  readsStackOnSuccess?: (g: Game, source: Piece) => boolean
  // Smart can combine independent reductions to reach a trash or derez
  // threshold. Stealth credits can only be spent once across all copies.
  iceRemoval?: (g: Game, source: Piece, ice: Piece) => {
    threshold?: number
    reduction?: number
    stealthReduction?: number
  }
  // Public conditions only. The operation need not actually be in HQ.
  damageThreat?: {
    applies: (g: Game) => boolean
    requiresTag?: true
    preventCost?: number
  }
  // How many uses can still cover the cost of preventing damage?
  emergencyGain?: (g: Game, source: Piece) => number
  installBefore?: 'rez' | 'encounter'
  needsEncounterCredits?: (g: Game, source: Piece, ice: Piece) => boolean
  // Does this breaker have an interface available against this ice?
  pumpTarget?: (g: Game, source: Piece, ice: Piece) => boolean
  // Other reasons to highlight a boost in an already open private menu.
  pumpBenefit?: (g: Game, source: Piece, ice?: Piece) => boolean
  // Only these keys survive being trashed by the Runner during access.
  persistent?: { mod?: string[]; on?: string[] }
  revealFromRD?: boolean
  installLocalOnSelf?: true
  mandatoryAccessTrash?: true
  copiesAgendaText?: true
  rezBeforeExpose?: true
  remembersRuns?: true
  tracksNewRemote?: true
  tracksBreakers?: true
  agendaCounterIncome?: number
  fundsLocalInstall?: true
  tracksFirstIceRez?: true
  tracksBasicRun?: true
  onRunClickLoss?: (g: Game, p: Piece) => void
  psiIncome?: number
  firstRootAdvanceIncome?: number
  firstNetThisRun?: true
  remembersRunnerTurn?: true
  onFirstRunnerSpend?: (g: Game, p: Piece, duringAction: boolean) => void
  removeBeforeHeap?: true
  hostedCondition?: true
  recurringAmount?: (g: Game, p: Piece) => number
  rezAsNonIce?: (g: Game, p: Piece) => boolean
  replacementSub?: Subroutine & {
    applies: (g: Game, source: Piece) => boolean
  }
  paidPrevention?: boolean
  recurring?: number
  removeOnUninstall?: boolean
  suppressHost?: boolean
  suppressHosted?: boolean
  noHost?: boolean
  // Cards this host can hold in a starting position. Stored cards are inactive.
  hosts?: {
    installed: boolean
    side: Side
    face?: 'down' | 'either'
    limit?: number
    distinct?: boolean
    accepts?: (card: Card, host: Card) => boolean
  }
  // An installed card that can attach itself to a different card.
  attachesTo?: (host: Card) => boolean
  iceSlot?: string
  printedSubs?: Definition['subs']
  // Representative subroutines after rez for ice with a variable list.
  previewSubs?: Effect[]
  discardTriggers?: string[]
  location?: (server: string) => boolean
  hostDiscount?: (g: Game, p: Piece, target: Piece) => number
  refusedRun?: (g: Game, p: Piece) => void
  runRestriction?: (g: Game, p: Piece, server: string) => Message | undefined
  runCost?: (g: Game, p: Piece, server: string) => number
  runClicks?: (g: Game, p: Piece, server: string) => number
  variableCost?: (g: Game, p: Piece, modifier: number, waiveAdditional?: true) => {
    max: number; prompt: Message; purpose?: Action['pickPurpose']; suggested?: number
  }
  payExtra?: Effect
  blanksIdentities?: boolean
  blanksOpponent?: true
  creditFor?: (g: Game, p: Piece, purpose: string, target?: Piece) => boolean
  /** An ability requires credits from Stealth cards. */
  stealthCost?: true
  /** Holding this many credits at turn end incurs a penalty. */
  creditUpkeep?: number
  /** Clicks gained on playing the first Run event each turn, before it resolves. */
  firstRunEventRefund?: number
  /** Would spending from this installed source consume the card's first-use bonus
   * this turn? Checked both when active and when paying to install the card. */
  creditReward?: (g: Game, p: Piece, source: Piece) => boolean
  /** Pool credits guaranteed by a qualifying spend from an installed card. */
  creditRewardIncome?: number
  empty?: Effect
  play?: Effect
  payExtraRestriction?: (g: Game, p: Piece) => Message | undefined
  playRestriction?: (g: Game, p: Piece) => Message | undefined
  // The card remains legal if its effect currently lacks a useful target.
  playWarning?: (g: Game, p: Piece) => Message | undefined
  install?: Effect
  rez?: Effect
  // Marks with this prefix last for one continuous rez, even if the
  // source is blank when it derezzes.
  rezMarkPrefix?: string
  stolenActive?: boolean
  legacyStolenActive?: true
  // Public score-area relevance between windows. By default an agenda
  // with active text remains relevant while it has agenda counters.
  scoreEffect?: Side | ((g: Game, p: Piece, side: Side) => boolean)
  faceup?: boolean
  requirement?: Value
  stealFee?: Value
  /** Number of grip cards required for a printed damage cost in beforeSteal. */
  stealDamageCost?: number
  stealLabel?: Message
  canSteal?: (g: Game, p: Piece) => boolean
  scoreRestriction?: (g: Game, p: Piece) => Message | undefined
  beforeSteal?: Effect
  beforeScore?: Effect
  addedToScore?: (g: Game, p: Piece, side: Side, origin: string) => void
  score?: Effect
  steal?: Effect
  access?: Effect
  trash?: Effect
  blocksSubSpending?: (g: Game) => boolean
  encounter?: Effect
  subs?: Effect[] | ((g: Game, p: Piece) => Subroutine[])
  /** The Corp can trash at most one installed Runner card with this ice per encounter. */
  singleRigTrash?: true
  on?: Record<string, Effect>
  /** This trigger cannot match events caused by its own resolution. */
  nonrecursiveTrigger?: string
  /** Test this static condition at each checkpoint, including between paid abilities. */
  staticTrigger?: string
  tracksRunnerDerez?: boolean
  mod?: Record<string, Value>
  // Optional intrinsic install cost. The quote reflects the best discount.
  installDiscount?: (g: Game, p: Piece, discount: number) => Flow | undefined
  discountPerProgram?: (program: Piece) => number
  cost?: Value
  strength?: Value
  /** Recompute each lasting boost even after the source leaves play. */
  ongoingStrength?: (source?: Piece) => number
  // Describe a card's own strength condition, even if it gives no bonus.
  strengthLabel?: (p: Piece, amount: number) => Message | undefined
  advanceable?: boolean
  advanceRestriction?: (g: Game, p: Piece) => Message | undefined
  advanceRezzedOnly?: true
  advanceUnrezzedOnly?: true
  releaseTarget?: (g: Game, p: Piece) => void
  tracksCreditUsed?: true
  agendaToll?: (g: Game, p: Piece, server: string) => boolean
  hostsIdentity?: true
  gripTrashDraw?: number
  canDiscountWith?: (g: Game, p: Piece, trash: Piece) => boolean
  gainOnGripTrash?: number
  discountByTrash?: (g: Game, p: Piece, target: Piece, discount?: number, removeAfter?: boolean) => Flow
  removeAfterPlay?: true
  bioroidPrefix?: Subroutine
  rezOnApproach?: true
  rezBeforeBreak?: true
  installsIceOnSelf?: (ice: Piece) => boolean
  extraMemory?: (p: Piece) => number
  memoryWaived?: (g: Game) => boolean
  encounterGrantedSub?: Subroutine
  noAIBreak?: true
  denyAI?: (g:Game,p:Piece)=>boolean
  onlyEndSub?: true
  breakTarget?: (g: Game, p: Piece, ice: Piece) => Message | undefined
  copySubtype?: string
  noBypass?: true
  cannotLower?: true
  immuneToTrash?: true
  noAccess?: true
  noDerez?: true
  noUninstall?: true
  replaceSubtype?: (g: Game, p: Piece, type: string) => boolean | undefined
  tracksStealth?: true
  remembersClickBreak?: true
  hostIce?: boolean
  hostRezzedIce?: boolean
  requiresRigHost?: boolean
  programHost?: (g: Game, host: Piece, target: Piece) => boolean
  tracksHeapInstall?: boolean
  tracksGripHardware?: true
  taxChosenServer?: true
  tracksCorpDamage?: true
  tracksPassedIce?: true
  tracksBrokenIce?: true
  // A restriction on all activations, including a pump or planned break.
  programUse?: {
    allowed: (g: Game, p: Piece) => boolean
    used: (g: Game, p: Piece) => void
  }
  tracksProgramUse?: true
  usesAccessQuota?: true
  tracksRigTrash?: true
  remembersScore?: true
  blanksUniqueRoot?: true
  tracksTrashAccess?: true
  tracksFirstSelfTrash?: true
  turnDownOnTrash?: true
  tracksDamageCount?: true
  tracksTrashCost?: true
  uninstall?: Effect
  extraPlayClicks?: number
  sharesViruses?: true
  protectsVirus?: true
  spentVirus?: (g: Game, p: Piece, t?: Piece, other?: Piece) => Flow
  freeHostedMemory?: boolean
  tracksVirus?: boolean
  firstDamage?: 'net' | 'meat'
  maxPrintedBreak?: Value | { limit: number; server?: string; advancement?: number }
  // Positive prices cost credits, negative prices cost clicks. Default batch size is one.
  iceBreakCost?: number
  iceBreakCount?: number
  iceBreakRestriction?: 'untagged'
  // A repeatable interface paid only with this card's counters. The
  // matching manual ability still owns targeting, restrictions and payment.
  counterBreak?: { counter: 'power' | 'virus'; cost: number; amount: number; mode?: string }
  // An additional repeatable interface for one subroutine. Its condition
  // excludes strength so the planner can quote the required boosts too.
  alternateBreak?: { type: string; cost: number; enabled: (g: Game, p: Piece) => boolean; mode?: string }
  breaker?: {
    type: string
    pumpRun?: true
    pumpCost: number | Value
    pump: number | Value
    breakCost: number | Value
    breaks: number
    fixedBatch?: true
    target?: 'marked' | 'hostServer' | 'trojan' | 'zero' | 'central' | 'outermost' | 'innermost' | 'equal' | 'host' | 'chosenServer'
    onBreak?: Effect
  }
  rezDiscount?: Value
  replacesRezCost?: true
  payRez?: (g: Game, p: Piece, normalCost: number) => Flow<number>
  additionalRezCost?: (g: Game, p: Piece) => Flow<RezPayment>
  rezRestriction?: (g: Game, p: Piece, discount: number) => Message | undefined
  when?: Record<string, (g: Game, p: Piece, target?: Piece) => boolean>
  // Smart-order prediction only. False guarantees no nested reaction to a
  // future occurrence, before its ordinal has been counted by the engine.
  couldReact?: Record<string, (g: Game, p: Piece, target?: Piece) => boolean>
  conditionalBreak?: true
  nonTrashAccess?: boolean
  paysAccessTrashCost?: boolean
  payUnderTrashProhibition?: boolean
  // Only this optional ability can be declined across copies for one window.
  // 'trash' instead covers identical rewards on one copy for a single batch.
  declineRest?: {
    since?: number
    timing: 'access' | 'beforeArchivesAccess' | 'encounter' | 'runStart' | 'score' | 'steal' | 'turnEnd' | 'trash'
    hint?: Message
    // Archives Quick picks may answer this printed yes/no question on
    // exactly the quoted target. Without a question, use the access menu.
    quick?: { action: 'host' | 'remove'; question?: string }
    // The effect is identical when this copy is the subject of the trigger.
    sameOnSelf?: true
  }
  // on.access only records information for later, without changing choices this breach.
  recordsAccess?: boolean
  oncePerTrash?: boolean
  accessAbilities?: (g: Game, p: Piece, target: Piece) => Option[]
  discardAbilities?: Abilities
  expend?: Effect
  handAbilities?: Abilities
  identityAbility?: (g: Game, p: Piece) => View['corp']['identityAbility']
  quickAbility?: Action['quickAbility'] & { mode?: string; badge?: Message }
  abilities?: Abilities
}
export interface Game {
  readonly legacyChoices: boolean
  /** The agreed room format, if public. Used only for Smart bluff coverage. */
  readonly cardPoolVersion?: number
  readonly publicFormat?: string
  readonly goal: number
  readonly heistEffects?: { extraAccess(g: Game, server: string): number }
  corp: PlayerState
  runner: PlayerState
  /** The card responsible for the currently resolving ability, including copied effects. */
  readonly effectSource?: Piece
  /** Design that supplied the resolving arrow, even if another ice copied it. */
  readonly firingPrint?: string
  readonly effectAction?: CardAction
  readonly spendingBlocker?: Piece
  active: Side
  turn: number
  serial: number
  flags: Record<string, number>
  turnChoices?: TurnChoice[]
  readonly firstEncounters: readonly Piece[]
  // Turn-limited restrictions persist even when their source leaves play.
  blockedIceSubtypes?: Set<string>
  distinctAction?: { fallbackCredits: number; source?: Piece }
  run?: Run
  priorityIntent?: PriorityIntent
  resolving?: { event: string; activeCard: Piece }
  servers: Site[]
  rig: Piece[]
  breakLimit(ice: Piece, source: Piece): number
  printedLeft(ice: Piece, source: Piece): number
  removeTags(n: number, source?: Piece, purpose?: 'basic' | 'rez' | 'endRun'): Flow
  badPublicity(n: number, setup?: 'initial'): Flow
  removeBadPublicity(n: number, host?: Piece): void
  finish(side: Side, condition: WinCondition, detail?: L.Message, origin?: { entry: EventRef }): never
  memory(): number
  maxMemory(contribute?: ModifierObserver): number
  handSize(side: Side, contribute?: ModifierObserver): number
  destinations(p: Piece): { id: string; label: string }[]
  runFee(server: string): number
  mod(key: string, target?: Piece, side?: Side, contribute?: ModifierObserver): number
  subtype(p: Piece, type: string): boolean
  hosted(host: Piece): Piece[]
  hostIdentity(p: Piece, id: string): void
  host(host: Piece, p: Piece, faceup?: boolean): void
  rehost(host: Piece, p: Piece, source?: Piece): void
  installed(side: Side): Piece[]
  activeCards(side?: Side): Piece[]
  strength(p: Piece, contribute?: ModifierObserver): number
  spendBreakCounter(p: Piece, counter: 'power' | 'virus', n?: number): void
  // A number grants temporary strength. A card can instead pay for a
  // lasting change to the counter its strength depends on.
  boost(p: Piece, change: number | (() => void), payment?: EventRef): void
  delayForTurn(p: Piece): void
  noteVirus(p: Piece): void
  usedOptional(side: Side, focus?: Piece): void
  groupBreakDeclines(side: Side): boolean
  manualTiming(side: Side): boolean
  choiceMenu(side: Side, question: Message, options: RuleChoice[], focus?: Piece, publicPurpose?: Action['pickPurpose'], context?: ChoiceContext): Decision
  pickMenu(side: Side, question: Message, list: Piece[], deck: boolean, optional: boolean, focus?: Piece, details?: PickDetails): Decision
  choose(side: Side, question: Message, options: RuleChoice[], focus?: Piece, publicPurpose?: Action['pickPurpose'], context?: ChoiceContext): Offer<number>
  pick(
    side: Side,
    question: Message,
    options: Piece[],
    optional?: boolean,
    focus?: Piece,
    details?: PickDetails,
  ): Offer<Piece | undefined>
  installDestination(
    p: Piece,
    question: Message,
    sites: { id: string; label: string }[],
    discount?: number,
    split?: boolean,
  ): Offer<string>
  yes(side: Side, question: Question, focus?: Piece, pickPurpose?: Action['pickPurpose']): Offer<boolean>
  // A rule that exposes a secret without revealing a card or logging a
  // private observation must still close the free rewind window.
  disclose(): void
  turnFace(p: Piece, faceup: boolean): void
  revealCards(side: Side, pieces: Piece[], options?: RevealOptions): void
  lookAtTop(deck: Side, top: Piece[], options?: LookOptions): void
  attribution(target?: Piece, source?: Piece | Piece[], publicPrints?: CardTitle[]): L.Message[]
  hiddenMessage(p: Piece): L.Message
  effect(type: EffectType, text: L.StructuredLog, origin?: LogOrigin): EventRef
  log(text: L.StructuredLog, audience?: Side): void
  logPlayNote(p: Piece, note: Message): void
  claimPayment(entry: EventRef): void
  trackPointCounters(card: Piece): ((entry: EventRef) => void) | undefined
  logBoard(detail: BoardDetail | BoardDetail[], text: L.StructuredLog, source?: Piece | Piece[]): EventRef
  logSelection(side: Side, text: L.StructuredLog): void
  report(event: PlayEvent, text: L.StructuredLog, audience?: undefined, detail?: BoardDetail, origin?: LogOrigin): EventRef
  report(event: PlayEvent, text: L.StructuredLog, audience?: Side, detail?: BoardDetail, origin?: LogOrigin): void
  drawTogether(n?: number): Flow
  runnerDrawLimit(): number
  draw(side: Side, n: number): Flow
  gain(side: Side, n: number, source?: Piece | string, receipt?: GainReceipt): void
  withdraw(card: Piece, amount: number, order?: 'poolFirst'): number
  changeClicks(side: Side, amount: number, source?: Piece, receipt?: 'included'): void
  spendClicks(side: Side, amount: number, source: Piece | Piece[]): void
  loadCounters(card: Piece, type: 'agenda' | 'power' | 'virus', amount: number, action: 'install' | 'play' | 'rez' | 'score' | 'boost'): void
  store(card: Piece, amount: number, action?: 'install' | 'rez' | 'click' | 'play' | 'run' | 'runStart'): number
  gainFrom(source: Piece, n: number): Flow
  money(side: Side, purpose?: string, target?: Piece): number
  paysTrashCost(purpose: string, target?: Piece, type?: string): boolean
  fund(side: Side, n: number, options?: FundingOptions): Flow
  placeAdvancement(target: Piece, amount: number, source: Piece | 'pool', receipt?: 'included'): void
  moveAdvancement(from: Piece, target: Piece, amount: number): void
  damage(n: number | DamageFormula, type: DamageType, source: Piece, cost?: boolean, preventable?: boolean): Flow
  tag(n: number, asCost?: boolean, source?: Piece): Flow
  uninstall(p: Piece, zone: 'hand' | 'deck' | 'discard' | 'other' | 'removed' | 'scored', side?: Side): Flow
  removeFromGame(p: Piece, text?: L.StructuredLog): void
  accessDamage(): boolean
  accessedInArchives(p: Piece): boolean
  switchIdentity(id: string): void
  startWithCard(id: string, side: 'runner'): void
  startWithUpgrade(id: string): Flow
  createEvent(id: string, host?: Piece): void
  installFacedown(cards: Piece[], source: Piece): Flow
  trashCosts(cards: Piece[]): Flow
  trashAsCost(p: Piece): Flow
  trash(p: Piece, faceup?: boolean, receipt?: TrashReceipt): Flow
  move(p: Piece, zone: 'hand' | 'deck' | 'discard' | 'other' | 'scored', side?: Side, context?: MoveContext): void
  trashMany(cards: Piece[], actor?: TrashActor, mode?: 'cost' | 'faceup' | 'sabotage' | 'unpreventable'): Flow
  shuffle(side: Side, batch?: ShuffleBatch): void
  random(n: number): number
  install(p: Piece, server?: string, discount?: number, position?: number): Flow
  /** The effect explicitly installs the revealed copy without a hidden choice. */
  installRevealed(p: Piece, server?: string, discount?: number): Flow
  swapCorpCard(old: Piece, next: Piece, from?: 'hq'): Flow
  installAndRez(p: Piece, totalDiscount: number, source?: 'agenda', destination?: string): Flow
  canInstall(p: Piece, discount?: number): boolean
  rez(p: Piece, discount?: number): Flow
  rezFreeGroup(group: Piece[]): Flow
  score(p: Piece): Flow
  agenda(p: Piece, side: Side, ignoreCosts?: boolean): Flow
  addToScore(p: Piece, side?: Side, bonusPoints?: number): void
  canScore(p: Piece): boolean
  access(p: Piece, scope?: { protectAgenda: Piece }): Flow
  breach(server: string, scope?: 'off-run', skipRoot?: boolean, firstHQ?: Piece): Flow
  encounterIce(p: Piece): Flow
  fireSub(ice: Piece, sub: Subroutine): Flow
  play(p: Piece, removeAfter?: boolean): Flow
  canPlay(p: Piece): boolean
  playCost(p: Piece, waiveAdditional?: true): number
  subs(ice: Piece): Subroutine[]
  makeRun(server: string, source?: Piece, props?: Partial<Run>): Flow
  jackOut(): Flow
  endRun(): void
  breakSubs(p: Piece, n: number, targets?: BreakTargets, creditsPaid?: number): Flow
  emit(event: string, target?: Piece): Flow
  forfeitReactions(agendas: Piece[], side: Side, hosted: Piece[]): Flow
  successfulTrace(target: Piece, trace: import('./trace.ts').TraceResult): Flow
  observes(event: string, target?: Piece): boolean
  deckIncludes(side: Side, accepts: (rule: Definition) => boolean): boolean
}

// Populated by registry.ts before any effects run. Keep pack imports acyclic.
export const registry: Record<string, RegisteredDefinition> = Object.create(null)

// Off-run breaches and end-of-run reactions retain run context for reference,
// but costs and conditions restricted to "during a run" no longer apply.
export const duringRun = (g: Game) => !!g.run && !g.run.flags.offRun && g.run.phase !== 'run-end'
