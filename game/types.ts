import type { Message } from './engine/messages.ts'
export type Side = 'corp' | 'runner'
export type RowId = string
export const validOpaqueId = (v: unknown): v is string =>
  typeof v === 'string' && /^[a-zA-Z0-9_-]{14,64}$/.test(v)
// A draw ends the match without assigning either seat a win.
export type Winner = Side | 'draw'
export type MissionId =
  | 'theft'
  | 'receipt'
  | 'terms'
  | 'license'
  | 'line'
  | 'vault'
  | 'clinic'
  | 'photo'
  | 'fraud'
  | 'envelopes'
  | 'ballots'
  | 'renew'
  | 'seal'
export type MissionView = { id: MissionId; progress: number[]; targets: string[] }
type SeatSetup = { hand?: string[]; discard?: string[]; credits?: number }
export type MissionSetup = {
  corp?: SeatSetup & { scoredAgenda?: string; readyIce?: string; readyIceIndex?: number }
  runner?: SeatSetup & { keepPreset?: boolean }
  rig?: string[]
  rigPower?: Record<string, number>
  heistIntel?: import('./heist/plans.ts').IntelSetup
  systemCards?: { id: string; lane: string }[]
  servers?: { id: string; ice?: string[]; root?: string[] }[]
}
// Potential outcomes a player can anticipate. Conditions, replacement
// effects and prevention are still evaluated only when the subroutine fires.
export type SubEffect = Readonly<{
  // Exact public replacement in this window, before any prevention.
  replacement?: string
  copySub?: true
  end?: 'run' | 'unless' | 'conditional'
  endOnOddCost?: true
  noSteal?: true
  noSpend?: true
  /** Piles a Corp installation can use. No candidate or private state. */
  installFrom?: 'hq' | 'archives' | 'hqArchives' | 'rd5'
  installRequired?: true
  iceOnly?: 'outer' | 'inward' | 'inwardBioroid'
  damage?: number
  damagePerTag?: true
  core?: true
  tag?: true
  trash?: true
  returnToGrip?: true
  selfTrash?: true
  /** The complete subroutine benefits the Runner or has no harmful effect. */
  safeToFire?: true
  runnerGain?: number
  credit?: true
  creditLoss?: number
}>
export type AbilityStatus = { label: string; used: boolean }
export type Face = {
  uid: string
  id?: string
  // The Runner knows this installed, facedown copy from a prior disclosure.
  // Only for looking up its print. It grants no visibility into live abilities.
  seenId?: string
  // A limit applies to one ability. An unused ability may still need
  // the right window, a legal target or a cost the player can pay.
  turnLimits?: AbilityStatus[]
  runLimits?: AbilityStatus[]
  blockedServers?: string[]
  // Unhosted cards outside the usual piles. Older views omit the distinction.
  otherZone?: 'resolving' | 'removed' | 'aside'
  rezzed?: boolean
  // Disclosed card still lying facedown on the table or in Archives.
  facedown?: boolean
  // Only the owner sees this flag, only during the turn of installation.
  installedThisTurn?: boolean
  // An ongoing effect in this score area, even outside a paid window.
  scoreEffect?: boolean
  /** Effective value in a score area when modified. */
  points?: number
  /** This public condition's contribution to its scored host's value. */
  pointsModifier?: number
  counters?: Record<string, number>
  /** This public card's credit counters recur. An absent balance means zero. */
  recurringCredit?: true
  /** The public bank itself has the Stealth subtype. */
  stealthCredit?: true
  hosted?: Face[]
  /** Visible sleeve of a hidden attachment, independent of its host. */
  hostedSide?: Side
  hostedState?: 'installed' | 'held'
  /** A public event or operation hosted as a condition counter. */
  hostedCondition?: true
  suppressesHost?: true
  /** Public source of the loss of all abilities, even on an unrevealed target. */
  suppressed?: { source: string; until: 'event' | 'run' | 'corpTurn' | 'nextCorpTurn' }
  strength?: number
  // Contributions to the live total, excluding printed strength. Older
  // recordings have just the total. Labels never identify a private source.
  strengthSources?: ModifierPart[]
  iceTypes?: string[]
  advancement?: number
  // More advancement can improve this installed agenda. Corp shortcut hint only.
  overadvanceBenefit?: true
  // Present on the actual rows of a live encounter, including granted rows.
  subs?: { rowId?: RowId; label: string; labelMessage?: Message; broken: boolean; fired: boolean; granted?: true; subEffect?: SubEffect }[]
  selected?: boolean
  face?: number
  title?: string
}
export type Player = {
  identity: Face
  // A stable owner-only control. Legal activations still come from actions.
  identityAbility?: { caption: string; clickCost: number; creditCost?: number; used?: boolean }
  hand: Face[]
  discard: Face[]
  scored: Face[]
  deck: number
  deckOrder?: string[]
  credits: number
  points: number
  goal: number
  clicks: number
  handSize: number
  // Public modifiers only. Core damage has its own resolution event.
  handSizeSources?: { id: string; uid: string; amount: number }[]
  memorySources?: { uid: string; amount: number }[]
  memory?: number
  maxMemory?: number
  tagPrice?: number
  tags?: number
  badPub?: number
  playedDouble?: boolean
  playedRunEvent?: boolean
  trashableAccess?: boolean
  other: Face[]
}
export type Server = {
  marked?: boolean
  id: string
  label: string
  ice: Face[]
  root: Face[]
  /** Public upgrades trashed on access whose text lasts for the run. */
  persistentUpgrades?: string[]
}
// Authored plans and price quotes index the full list, including broken rows.
// Live commands bind those picks to the identities on that exact snapshot.
export type BreakPlan<Row = number> = { ice: string; subs: Row[] }
export type ArchivesPlan = { key: string; source?: string }[]
export type ArchivesOffer = {
  safe: boolean
  steal?: true
  tools: { uid: string; id: string; action: 'host' | 'remove'; price: number; safe: boolean; replace: boolean; remaining?: number }[]
}
// Every unassigned account, in any order. A card source is its physical UID.
export type FundingPlan = { source: string; amount: number }[]
// The property name identifies the entire selection. Keep compound
// instructions (e.g. a grip payment with chosen rows) in one variant.
type MoveSelections<Row> = {
  reverseGroups: true
  orderKeys: string[]
  pickKeys: string[]
  trashInstalled: string[]
  // A UID preselects one copy in the review. Only trashInstalled commits it.
  reviewPrograms: true | string
  breakPlan: BreakPlan<Row>
  fundingPlan: FundingPlan
  discards: string[]
  passOnApproach: true
  keepTurnPass: true
  runServer: string
  iceHost: string
  rigHost: string
  gripBreak: { ice?: string; subs: Row[]; cards: string[] }
  archives: { quote: string; picks: ArchivesPlan }
}

// A plain click has no field. Each other variant requires exactly its
// own field, including when a plan comes from a variable or spread.
type PlainMove = Partial<Record<keyof MoveSelections<never>, never>>
export type MovePlan<Row = number> = PlainMove | {
  [K in keyof MoveSelections<Row>]: Pick<MoveSelections<Row>, K> & Omit<PlainMove, K>
}[keyof MoveSelections<Row>]

export type CounterCost = { type: import('./engine/gameplayMessages.ts').PumpCounter; count: number }

export type CardPayment = { kind: 'trashSelf' } | { kind: 'flipHostedCopy' } | { kind: 'trashGrip'; count: number }

export function validCardPayment(v: unknown): v is CardPayment {
  if (!v || typeof v !== 'object' || !Object.hasOwn(v, 'kind') || !('kind' in v)) return false
  if (v.kind === 'trashGrip') return Object.keys(v).length === 2 && 'count' in v && Object.hasOwn(v, 'count') &&
    typeof v.count === 'number' && Number.isSafeInteger(v.count) && v.count > 0 && v.count <= 512
  return Object.keys(v).length === 1 && (v.kind === 'trashSelf' || v.kind === 'flipHostedCopy')
}

export type BreakQuote = {
  // Strength counters are paid once. Break counters are paid per batch.
  counterBoost?: CounterCost
  // A quoted amount never chooses a particular virus donor.
  breakCounter?: CounterCost & { from?: 'installed' }
  ice: string
  eligible: number[]
  native?: number[]
  nativeLimit?: number
  max: number
  boost: number
  price: number
  per: number
  clicks?: number
  // The breaker itself is a cost, including when it copies an interface.
  trashSelf?: true
  cardPayment?: CardPayment
  // A specialty ability authorizes just one activation. Its cost can
  // include counters, trashing a card, or credits per selected row.
  otherCost?: string
  otherCostMessage?: Message
  exact?: number
  // Each activation needs a full batch unless fewer legal targets remain.
  fixedBatch?: true
}
type ChoicePurpose =
  | 'optional' | 'accessLimit'
  | 'access' | 'markIce' | 'hostOnIce' | 'host' | 'install' | 'replace' | 'trash' | 'discard'
  | 'recover' | 'order' | 'run' | 'targetServer' | 'mode' | 'jackOut' | 'fireSub'
  | 'playOperation' | 'moveUpgrade' | 'advance' | 'removeAdvancement' | 'derez'
  | 'recycle' | 'returnToDeck' | 'draw' | 'forfeit' | 'psiBid' | 'preventDamage' | 'removeTags' | 'recoverAgenda' | 'purge'

export type Action = {
  // Comparison only. Commands always use the new decision's key.
  repeatKey?: string
  earlyAnswer?: true
  labelMessage?: Message
  terms?: import('./engine/actionTerms.ts').ActionTerms
  // Optional on earlier recordings. The canonical label is kept for old clients.
  message?: import('./engine/gameplayMessages.ts').ChoiceMessage
  key: string
  kind: string
  label: string
  card?: string
  server?: string
  target?: string
  dynamic?: string
  secondary?: boolean
  playWarning?: string
  playWarningMessage?: Message
  emptyPurge?: boolean
  // The portion of a full break's creditCost spent raising strength.
  boostCredits?: number
  counterBoost?: CounterCost
  breakCounter?: CounterCost
  breakQuote?: BreakQuote
  // Grip payments need an explicit card for each strength activation.
  gripPump?: number
  gripBreak?: BreakQuote & { cards: number }
  // Also offer to pass the immediately following paid window on this approach.
  passOnApproach?: boolean
  keepTurnPass?: boolean
  subIndex?: number
  // Display hints for single, already priced choices. They never accept a break plan.
  exceptSub?: number
  protectSub?: number
  // The printed position of a firing-order choice. Does not change its key.
  orderSub?: number
  breakingCard?: string
  // Optional hint for a Yes immediately followed by one mandatory break.
  paidSub?: { ice: string; eligible: number[]; price: number; skipRepeats?: boolean }
  subEffect?: SubEffect
  // Remaining selections, on a discard choice or a safe end-turn shortcut.
  discardCount?: number
  replaces?: string[]
  installCost?: number
  // An effect can fix the destination while the player chooses a card.
  fixedServer?: string
  // First-run destinations for a play or ability with predictable targeting.
  runTargets?: string[]
  // Public board addresses only, including the backs of unrezzed ice.
  iceHosts?: string[]
  rigHosts?: { uid: string; cost: number }[]
  // Trashing during a Corp install. Minimum is for ice affordability.
  // Required identifies conflicting root cards. Cost assumes keeping every
  // optional card, and is omitted when splitting an install/rez discount.
  programInstall?: 'optional' | 'required'
  programTargets?: string[]
  serverInstall?: {
    server: string
    zone: 'ice' | 'root'
    minimum: number
    required?: string[]
    cost?: number
    // Exact install cost indexed by the number of ice selected to trash.
    costsByRemoval?: readonly number[]
    // Older offers use the cost after removing all ice as a floor.
    emptyCost?: number
    inwardFrom?: string
  }
  // Price and capacity of the offered activation. A selective break
  // (possibly several activations) has its own breakQuote.
  creditCost?: number | null // null means X, chosen when paid
  costExplanation?: Message // Live surcharge tooltip. Never part of an action identity.
  poolAfter?: number // guaranteed pool balance immediately after this payment
  trashFromHQ?: number // additional cards the Corp must trash to remove this resource
  breakCount?: number
  /** Matching combined boost and break, even before it reaches strength. */
  encounterBreak?: string
  /** Printed interface behind a planned break. A pump can quote another mode. */
  breakMode?: string
  // This printed activation also powers this copy's offered full break.
  fullBreakActivation?: true
  abilityMode?: string
  // Live presentation order within a copy. Never identifies a choice.
  abilityOrder?: number
  clickCost?: number
  // A single, simple click ability eligible for direct activation on its card.
  singleClick?: true
  // An explicitly priced action that can skip opening the card menu.
  quickAbility?: { repeat?: true; spend?: CounterCost }
  cardPick?: boolean
  // Interchangeable copies can share a tile. Each still has its own move key.
  pickByTitle?: boolean
  // One-based position in an explicitly viewed top-of-deck group, never in a search.
  deckPosition?: number
  // Public intent for this seat. Private rule values are never projected.
  pickGain?: number
  pickVerb?: string
  pickVerbMessage?: Message
  defaultDecline?: boolean
  // The matching event, only on simultaneous ability choices.
  trigger?: string
  // The public card that distinguishes repeated triggers of one source.
  triggerSubject?: string
  // Relative order of one source's simultaneous instructions visible to this seat.
  triggerPart?: number
  triggerText?: string
  triggerMessage?: Message
  triggerIncome?: number
  pickPurpose?: ChoicePurpose
  /** Public print already named in a confirmation, never a hidden card. */
  knownTarget?: string
  // Seat-visible quantity and optional final credit payment, independent of
  // the action key, recorded mode and private answer identity.
  amountOffer?: {
    value: number
    pay?: number
    heading?: Message
    preview?: Message
    preferred?: boolean
    deliberate?: boolean
    replaces?: boolean
  }
  mode?: string | number
  // Effects assigned to A when making a split, or included in the offered group when choosing.
  splitMask?: number
  access?: 'steal' | 'leave' | 'trash' | 'ability'
  archives?: ArchivesOffer
  accessSource?: string
  accessUid?: string
  answer?: boolean
  abilityIndex?: number
  id?: string
}
export type DamageType = 'net' | 'meat' | 'core'
// This interrupt's result. Other interrupts can still change the remainder.
export type DamagePrevention = { type: DamageType; prevented: number; remaining: number }
export type DamageFormula = Readonly<{ base: number; bonus: number; reason: string }>
export type DamageHit = {
  formula?: DamageFormula
  kind: 'damage'
  type: DamageType
  amount: number
  lethal: boolean
  source?: string
  // Only installed sources have a board slot. An accessed central card
  // can have a public title without revealing its hand or deck handle.
  sourceUid?: string
  // Public card IDs in loss order. Only the Runner and omniscient replay
  // get the original grip handles, including for cards that move again.
  lost: readonly { id: string; uid?: string }[]
}
// Original target and public source when the run begins. A redirect
// changes the run view without starting another run.
export type RunStart = Readonly<{
  server: string
  // Credits granted at initiation, before any card or Heist bonuses.
  badPub?: number
  sourceUid?: string
  sourceId?: string
}>
export type RunTraversal = { iceAhead: number; reached: boolean; bypassed?: string }
// Both stops are public even when the same decision finishes the run.
// Returning to the outside of the same server is also a redirect.
export type RunRedirect = Readonly<{
  from: string; fromIceAhead: number
  server: string; iceAhead: number
}>
// The original server keeps the successful run. A replacement may
// breach another server, or perform an effect with no breach at all.
export type BreachReplacement = Readonly<{
  server: string
  source: Readonly<{ id: string; uid: string }>
  target?: string
  total?: number
}>
// Snapshot at declaration or a resolved stop. A redirected run can
// finish on a different server from its original target.
export type RunOutcome = Readonly<{
  server: string
  kind: 'success' | 'jack' | 'stop' | 'ice'
  iceAhead: number
  sourceUid?: string
  sourceId?: string
}>
// A strength increase can expire before the next decision. Only a
// compatible breaker crossing the threshold gets a matching ice value.
export type BreakerBoost = Readonly<{
  source: string
  ice: string
  from: number
  to: number
  matched?: number
  // Older recordings carried the payment separately from the event's cause.
  paymentAt?: number
}>
// One resolved activation. Indices refer to the encounter at the time
// of the break, even if a reaction changes the ice or ends the run.
export type SubroutineBreak = Readonly<{
  source: Readonly<{ id: string; uid: string }>
  ice: Readonly<{ id: string; uid: string }>
  indices: readonly number[]
  rowIds?: readonly RowId[]
  live: number
  full: boolean
}>
// Shares the access log entry's audience and ordinal. No central card
// handles or details of future accesses are retained here.
export type CardAccess = Readonly<{
  id: string
  from?: string
  index: number
  total?: number
}>
export type DrawEvent = {
  source?: string
  kind: 'draw'
  side: Side
  count: number
  // New hand handles in draw order for the drawing seat and full-info
  // viewers. An intervening move can invalidate a handle before rendering.
  uids?: readonly string[]
}
// Layout of costs and results in the transcript. These ordinals point to
// the owning caption in this viewer's log. CardAction identifies the cause.
export type ActionLink<Owner = number> = { owner: Owner; role: 'cost' | 'result' }
export type TrashEvent = Partial<ActionLink> & {
  cardPayment?: CardPayment
  kind: 'trash'
  side: Side
  // Source zone and server before moving. Older recordings only have side.
  zone?: string
  from?: string
  // The previous board slot, or a hand handle for viewers of that hand.
  uid?: string
  id?: string
  removed?: boolean
  // A replacement can send the card directly into the deck, skipping discard.
  destination?: 'deck'
  // Corp view of R&D entering Archives, before any subsequent reveal.
  facedown?: boolean
}
export type SabotageEvent = {
  kind: 'sabotage'
  side: 'corp'
  hq: number
  rd: number
  source?: string
  // Corp and full-information spectators only. HQ choices precede R&D.
  ids?: readonly string[]
}
export type InstallEvent = {
  kind: 'install'
  // Public slot of the host at the instant of installation.
  host?: string
  side: Side
  // The public ability responsible for this install, independent of
  // whether the installed card is faceup.
  source?: string
  // Installed slot. Older Runner events only identify the title.
  // A facedown Corp install has no id for the Runner.
  uid?: string
  id?: string
  zone?: string
  handUid?: string
}
export type ReturnEvent = {
  kind: 'return'
  side: Side
  destination: 'hand' | 'deck'
  // The old slot is public even when the card was facedown. Only a
  // viewer of the destination hand can follow it to its new handle.
  uid: string
  handUid?: string
  id?: string
  source?: string
}
export type ShuffleEvent = {
  kind: 'shuffle'
  side: Side
  source?: string
  // Only a batch from a single public pile. Never retain a chosen card,
  // either handle, or a place in the new deck order.
  from?: 'hand' | 'discard'
  count?: number
}
// Only a public reveal carries card IDs. Older recordings and private
// looks can have the same log cue, but cannot supply faces for the table.
// The revealing side can be looking at cards owned by its opponent.
export type RevealEvent = {
  kind: 'reveal'
  side: Side
  ids?: readonly string[]
  source?: string
  from?: 'deck' | 'hand' | 'discard' | 'installed' | 'aside'
}
// Plain pile changes. A hand slot is meaningful only to its owner. Neither
// a discard handle nor a position in a deck travels with a card into hiding.
export type TransferEvent = {
  kind: 'transfer'
  side: Side
  from: 'hand' | 'deck' | 'discard' | 'aside'
  destination: 'hand' | 'deck' | 'discard'
  // A Grip discard is faceup in the Heap. Its hand slot stays private.
  id?: string
  handUid?: string
  source?: string
  // The preceding public reveal showed exactly this card entering hand.
  revealed?: true
  // Only needed when another line intervened for this viewer.
  revealAt?: number
  revealEvent?: EventRef
}
// Neither bid is revealed until both players commit. Public funds are
// quoted before payment, including any run credits and restrictions.
export type PsiBid = {
  id: string; uid: string
  copiedFrom?: string
  available?: Record<Side, number>
  limit?: number // Shared bid cap if below two.
  poolLocked?: true // Income added to the Runner’s pool cannot be spent.
  match: string; differ: string
  matchMessage?: Message; differMessage?: Message
}
// One cost. Credits stay on their sources until the last amount is chosen.
export type Funding = {
  cost: number
  reason: string
  reasonMessage?: Message
  /** Public Corp card that can react to spending outside the pool. */
  warning?: string
  restriction?: 'stealth' | 'locked'
  sources: {
    kind: 'card' | 'run' | 'pool'
    uid?: string
    total: number
    assigned?: number
    suggested?: number
    rewards?: string[]
    recurring?: boolean
    stealth?: boolean
    trashOnEmpty?: boolean
  }[]
}

// Public throughout a trace bid. Only the deciding seat receives spend options.
export type TraceBid = {
  id: string
  uid: string
  base: number
  link: number
  corp?: number // credits already spent when the Runner decides
  runnerFirst?: true
  runner?: number // committed link boost if the order is reversed
  consequence: string
  consequenceMessage?: Message
}
export type VirusRemoval = { uid: string; amount: number }
export type PlayEvent =
  | { kind: 'recover'; side: Side; source?: string; handUid?: string; revealed?: true }
  | TransferEvent
  | { kind: 'prevent'; side: Side; id: string; uid: string; effect: string; effectMessage?: Message; intercept?: 'endRun' | 'encounter'; damage?: DamagePrevention }
  | { kind: 'psi'; id: string; uid: string; corp: number; runner: number; effect?: string; effectMessage?: Message }
  | (TraceBid & { kind: 'trace'; corp: number; runner: number; success: boolean })
  | { kind: 'play'; side: Side; id: string; uid?: string; action?: CardAction; grantedBy?: CardAction; zone?: string; clickCost?: number }
  | { kind: 'resolve'; side: Side; id: string; uid: string; destination: 'discard' | 'removed'; owner?: number; ownerEvent?: EventRef }
  | { kind: 'forfeit'; side: Side; id: string; uid?: string; points?: number }
  | { kind: 'remove'; side: Side; id?: string; uid?: string; zone?: string; from?: string }
  // The now-public handle, source server and value on entry. Older
  // recordings identify only the side and card title.
  | { kind: 'score' | 'steal'; side: Side; id: string; uid?: string; from?: string; points?: number }
  // Adding a card directly does not trigger scoring or stealing abilities.
  | { kind: 'addToScore'; side: Side; id: string; uid: string; from?: string; points: number }
  | { kind: 'discard'; side: Side; count: number }
  | { kind: 'mulligan'; side: Side }
  | RevealEvent
  | { kind: 'aside'; side: Side; from?: 'deck'; ids?: string[] }
  // Only the named seat and full-information recordings see this ordered prefix.
  | { kind: 'look'; side: Side; deck: Side; ids: string[]; revealed?: true }
  | ShuffleEvent
  | { kind: 'purge'; side: Side; removed?: VirusRemoval[]; clickCost?: number }
  | { kind: 'iceSwap'; side: Side; first: string; second: string }
  | { kind: 'run'; side: Side; replacedBy?: { id: string; uid: string }; start?: RunStart; redirect?: RunRedirect; replacement?: BreachReplacement; outcome?: RunOutcome; boost?: BreakerBoost; break?: SubroutineBreak; bypass?: boolean; access?: CardAccess; blockedSteal?: string }
  | { kind: 'successfulRun'; remote: boolean; outcome?: RunOutcome }
  | { kind: 'order'; side: Side }
  | { kind: 'turn'; side: Side; turn: number }
// Each effect groups the typed receipts from one resolution, even when
// the same card pays twice or grants several effects in one decision.
export const effectTypes = ['payment', 'funding', 'gain', 'board', 'runEnd', 'handLimit', 'audit', 'system', 'tags', 'badPub', 'damage'] as const
export type EffectType = typeof effectTypes[number]
export type EffectEvent = { kind: 'effect'; type: EffectType; cardPayment?: CardPayment }
export type SeatEvent = EffectEvent | PlayEvent | DamageHit | DrawEvent | TrashEvent | SabotageEvent | InstallEvent | ReturnEvent
  | { kind: 'peek'; side: Side; deck: Side; count: number }
// One public invocation, shared across perspectives and independent of captions.
export type CardAction = Readonly<{ kind: 'play' | 'ability' | 'subroutine'; key: string; id: string; uid: string }>
export type PublicOutcome = (Exclude<PlayEvent, { kind: 'look' }> | SabotageEvent) & { action?: CardAction }
// Stable within this audience's history. A positive viewer-local number
// addresses a legacy counted stream only. Neither is a caption position.
export type EventId = string
export type EventRef = EventId | number
export type CardCause =
  | { kind: 'card'; id: string; uid?: string; face?: number; playAt?: number; playEvent?: EventRef }
  | { kind: 'hidden' }
export type EffectCause = CardCause
  | { kind: 'sources'; sources: CardCause[] }
  | { kind: 'rule'; rule: string }
  | { kind: 'event'; event: EventRef }
  // Caption projection and older recordings only.
  | { kind: 'entry'; at: number }
export type BoardEvent = Readonly<SeatEvent & { eventId?: EventId; at: number; offset?: number; action?: CardAction; cause?: EffectCause }>
// Continuous effects are evaluated at decision boundaries. A change has
// an explicit action link or the sources contributing to the new value.
export type StatChange = { action?: CardAction; side: Side; uid?: string; cause: EffectCause } & (
  | { stat: 'strength' | 'advancement' | 'suppression' | 'faceup' | 'handSize' | 'maxMemory' | 'points' | 'goal'; from: number; to: number }
  | { stat: 'mission'; from: MissionView; to: MissionView }
  | { stat: 'iceTypes'; from: string[]; to: string[] }
  // Each new slot points to its former slot, or null for an added row.
  | { stat: 'subroutines'; from: Message[]; to: Message[]; previousRows?: (number | null)[] }
)
export type ModifierPart = { label: Message; amount: number; until?: 'run' }

// Board facts that share a caption with an action. The transcript filters
// private hand origins and assigns at independently per viewer.
export type BoardDetail =
  | { kind: 'price'; base: number; paid: number; parts: ModifierPart[]; extra?: Message }
  | { kind: 'rez' | 'derez' | 'flip' | 'subtype'; uid: string }
  | { kind: 'move'; uid: string; host?: string; fromHand?: { side: Side; uid: string } }
  | { kind: 'counter'; initial?: true; uid: string; counter: 'power' | 'virus' | 'agenda' | 'advancement' | 'badPub'; amount: number }
  | { kind: 'clicks'; side: Side; amount: number }
  | { kind: 'clickCost'; side: Side; amount: number }
  | { kind: 'mark'; server: string }
// Older views stored these alongside their corresponding events.
type LegacyBoardDetail =
  | { kind: 'boost' | 'resolve'; uid: string }
  | { kind: 'transfer'; side: Side; eventAt: number; offset: number }
export type BoardReceipt = Readonly<(BoardDetail | LegacyBoardDetail) & { at: number; event?: EventRef; action?: CardAction }>

export type ResourceChange = {
  // Opaque identity of this change, independent of its caption or funding
  // event. Earlier tapes only carry the ordered receipt rows.
  transactionId?: string
  action?: CardAction
  cause?: EffectCause
  // Numeric owners are visible transcript ordinals. Earlier tapes have no owner.
  owner?: number | 'unannounced' | 'bank' | 'movement' | 'payment' | 'legacy'
  // Gains already described by their caption. Earlier tapes also classified payments.
  activation?: 'boost' | 'break' | 'refund' | 'credit' | 'system'
  fundingAt?: number
  fundingEvent?: EventRef
  side: Side
  kind: 'credits' | 'runCredits' | 'storedCredits' | 'tags' | 'badPub'
  amount: number
  source: string
  sourceMessage?: Message
  bankMessage?: Message
  // Printed card ID only when this viewer is told the single source's name.
  sourceId?: string
  // Only published for a single, public identity. Do not infer a source
  // from a translated label or a combined payment.
  identity?: string
  // Public installed copy responsible for a pool gain or status change.
  // Older withdrawals used this for the bank instead.
  sourceUid?: string
  bank?: string
  reason?: 'paid' | 'expired'
  // Public account on a stored-credit load, payment, withdrawal or clearance.
  bankUid?: string
}
// Positive placements during this decision. Targets are public slots.
// A source can be anonymous if its identity or position is private.
export type Advancement = {
  uid: string
  amount: number
  source?: 'pool' | { uid: string; id?: string }
}
// Ordered costs and gains for a decision with a multi-click card effect.
// Unattributed entries include ordinary action costs paid in the same step.
export type ClickChange = { side: Side; before: number; amount: number; source?: { uid: string; id: string } }
// Only resolved, public consequences of an instruction. Pool balances
// exclude temporary or hosted credits and other cards' trigger effects.
export type CascadeEffect =
  | { kind: 'credits' | 'tags'; side: Side; before: number; after: number }
  | { kind: 'damage'; type: DamageType; amount: number }
  | { kind: 'endRun' }
export type CascadeRow = {
  label: string
  labelMessage?: Message
  status: 'live' | 'broken' | 'resolving' | 'fired' | 'skipped'
  effects?: CascadeEffect[]
  // A subroutine still fires when an interrupt stops part of its effect.
  prevented?: ({ kind: 'endRun'; source: string } |
    { kind: 'damage'; source: string; amount: number; type: DamageType })[]
}
export type Cascade = {
  seq: number
  event?: EventRef
  action?: CardAction
  // Display anchor for the last instruction fired, in this viewer's transcript. A
  // pre-receipt save can resume in the middle of an instruction.
  owner?: number | 'legacy'
  ice: { uid: string; id: string }
  rows: CascadeRow[]
  complete: boolean
  standalone?: true
}
// A declaration visible to this viewer. Card targets refer to board
// slots so an unrezzed target can be highlighted without naming its print.
export type PersistentChoice = {
  source: string
  id: string
  card?: string
  leavesAtRunEnd?: true
  server?: string
  value?: string
  valueMessage?: Message
  effect: string
  effectMessage?: Message
}
// Display only. These controls have no key, targets or executable choice.
export type UnavailableAction = {
  access?: 'steal' | 'trash'
  /** Keep a matching break or quick ability visible on this ice.
   * Differences in strength, resources or uses can disable it temporarily. */
  encounterBreak?: string
  encounterAbility?: string
  kind?: 'play' | 'install' | 'advance' | 'rez' | 'score' | 'trash-resource' | 'break' | 'pump' | 'expend'
  abilityMode?: string
  abilityOrder?: number
  terms: import('./engine/actionTerms.ts').ActionTerms
  reason: Message
}

export type BoardView = {
  side: Side
  corp: Player
  runner: Player
  rig: Face[]
  servers: Server[]
  choices?: PersistentChoice[]
}

export type TurnView = {
  turn: number
  active: Side
  decision: Side
  phase: string
  window?: import('./engine/timing.ts').Stop
  turnPasses?: Side[]
  // Successful centrals this turn, including a run without an access menu.
  centralRuns?: string[]
  /** Includes a successful remote even when no access decision followed. */
  successfulRun?: true
  /** On the Corp turn, whether the last Runner turn had a success. */
  lastSuccessfulRun?: true
  // Public printings and slots when the last Archives breach this turn
  // turned them faceup. A later move never updates these old handles.
  archivesRevealed?: { uid: string; id: string }[]
}

export type RunView = {
  // Public source while choosing a server and throughout the resulting run.
  runSource?: Readonly<{ uid: string; id: string; virusAccess?: number }>
  run?: {
    preventedStop?: boolean
    replacement?: BreachReplacement
    server: string
    phase: string
    position: number
    credits?: number
    ice?: string
    // An access can force an encounter without installing the ice.
    temporaryIce?: Face
    // Restrictions already imposed by a public run effect.
    noSpend?: true
    noAccess?: true
    noSteal?: true
    // Position on the run path, independent of any forced encounter.
    // Off-run encounters and breaches have no path. Older frames omit it.
    traversal?: RunTraversal | null
  }
  accessing?: CardAccess
  priorAccess?: Readonly<{ id: string; index: number; summary: string; summaryMessage?: Message }>
  prohibitedRuns?: Record<string, Message>
  // Only the Runner sees an intention while 6.9.4b is still open.
  movementChoice?:
    | { state: 'open' }
    | { state: 'queued' | 'interrupted'; choice: 'continue' | 'jack-out'; id?: string }
  cascades?: Cascade[]
}

export type SeatTiming = {
  // Only the deciding seat sees which policy or legal play opened a run window.
  pause?: { reason: 'held' | 'always' | 'able' | 'board' | 'ability'; key?: string }
  holding?: boolean
  reviewPrograms?: boolean
  manualFunding?: boolean
  manualWindows?: boolean
  stops?: import('./engine/timing.ts').Policies
}

type UnavailableActions = Record<string, UnavailableAction[]>

export type LiveControls = {
  /** Live explanations for this seat only. Never part of an offer or a recording. */
  unavailable?: UnavailableActions
  // Live authorization for an Archives plan. Ordinary order keys are unchanged.
  archivesQuote?: string
  // Only the waiting seat sees these. An empty list still permits a bluff.
  responses?: Action[]
  responding?: Side
  // Live seat controls. A planned click is private until it is actually played.
  nextActions?: Action[]
  nextUnavailable?: UnavailableActions
  nextAction?: Action
  // Private, one-shot choices while the other seat decides. The selected
  // key is live only and never appears in a shared replay.
  prepare?: {
    when: 'continue' | 'pass' | 'rez' | 'act' | 'resolve'
    window: import('./engine/timing.ts').Stop
    ice?: string
    actions: Action[]
  }
  prepared?: string
  // Initial composition for the viewing seat. Never shuffled order or the other deck.
  decklist?: Record<string, number>
}

export type DecisionView = {
  actions: Action[]
  // Acting seat only. Each copy keeps its own action key and board target.
  interchangeable?: string[][]
  prompt?: string
  promptMessage?: Message
  focus?: Face
  reaction?: {
    ordering?: boolean
    source?: string
    parent?: string
    pending?: string[]
    // The deciding seat alone sees its saved and scheduled order.
    order?: { cards: string[]; previous: boolean; added: string[]; changed: string[]; missing: number }
    queued?: { id: string; uid: string; subject?: string }[]
  }
  // Only the deciding seat sees an answer given before its trigger.
  earlyChoice?:
    | { state: 'open'; id: string }
    | { state: 'queued' | 'interrupted'; id: string; answer: Message; interruptedBy?: string; changed?: true }
  funding?: Funding
  traceBid?: TraceBid
  // During an interrupt, amount is the damage still pending. An unknown
  // source stays anonymous under the same rule as the final damage receipt.
  incomingDamage?: { type: DamageType; amount: number; prevented: number; source?: string }
  psiBid?: PsiBid
  programInstall?: import('./programInstall.ts').ProgramInstall
}

export type SelectionView = {
  pickGroup?: { minimum?: number; commit: string; commitMessage?: Message; distinct?: boolean; remainder?: string; remainderMessage?: Message }
  pickHint?: string
  pickHintMessage?: Message
  /** Live title picker. The group suggests useful names, never limits eligibility. */
  naming?: 'heap' | 'archives' | 'runner' | 'agenda'
  // Private destinations for a sequence of picks. Completed steps name prints only.
  pickSteps?: { zone: string; zoneMessage?: Message; task: string; taskMessage?: Message; id?: string }[]
  pickProgress?: { picked: string[]; limit: number; orderedPrints?: string[] }
  // Printed order for each action's splitMask.
  splitEffects?: Message[]
  // When choosing between the two groups, identifies A independently of menu order.
  splitGroupA?: number
  effectChoices?: {
    step: number
    limit?: number
    rows: { mode: string; label: string; labelMessage?: Message; taken: number; warning?: string; warningMessage?: Message }[]
  }
}

export type ModeView = {
  mission?: MissionView
  puzzleCount?: number
  // Opponent only. Priority can return several times on one approach.
  puzzleApproach?: number
  heist?: import('./heist/rules.ts').HeistView
}

export type ReceiptView = {
  // Signed changes from this decision, with seat-visible causes only.
  receipts?: true
  resources?: ResourceChange[]
  /** Runner-visible links from a break request to actual ability invocations. */
  breakActivations?: { request: string; activation: string }[]
  boardReceipts?: BoardReceipt[]
  statChanges?: StatChange[]
  clickChanges?: ClickChange[]
  advancements?: Advancement[]
}

export type TranscriptView = {
  log: string[]
  logMessages?: import('./engine/logMessages.ts').StructuredLog[]
  // Total captions. Event at/offset fields locate related transcript rows.
  logCount?: number
  // Last viewer-local event ordinal. The array is a contiguous suffix.
  // Absent on recordings that only stored caption positions.
  eventCount?: number
  events?: BoardEvent[]
}

export type OutcomeView = {
  // Local ordinal of the decisive award. Older recordings may only have
  // the agenda and, briefly, a Deep Dive count.
  resultAction?: CardAction
  resultCause?: EffectCause
  agendaWin?: { source: string; from?: string; previous: number; at?: number; event?: EventRef; deepDive?: 1 | 2 }
  failedDraw?: number
  winner?: Winner
  winCondition?: import('./outcomes.ts').WinCondition
  reason?: string
  flatline?:
    | { kind: 'damage'; source?: string; amount: number; type: DamageType; grip: number; tags: number }
    | { kind: 'handSize'; limit: number }
}

// The browser and saved frames use one flat object. Each field belongs
// to a single part of the projection.
export type View =
  & BoardView
  & TurnView
  & RunView
  & SeatTiming
  & LiveControls
  & DecisionView
  & SelectionView
  & ModeView
  & ReceiptView
  & TranscriptView
  & OutcomeView

export type Frame = { corp: View; runner: View; omni?: View; spectator?: View; reversible: boolean }
