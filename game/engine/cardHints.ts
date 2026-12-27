import type { DamageType, Side } from '../types.ts'
import type { AccessHint } from './accessHints.ts'

// Public, serializable facts shared with browser hints. Conditions that
// depend on a position are evaluated from the deciding seat's view.
export type BreakDiscount = {
  allRemaining?: true
  subtype?: string
  minStrength?: number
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
  /** This design can only be created in play. It consumes no registered copy. */
  outsideDeck?: true
  /** Additional faceup opening copies. Registered copies may still be in the stack. */
  startingRig?: { choices: string[]; count: number }
  /** Installed link and hosted credits usable in a trace, regardless of source. */
  linkBonus?: number
  tracePool?: true
  /** The first trace of each turn ignores the Runner's link. */
  ignoreFirstTraceLink?: true
  /** Credits the Runner must bid per credit earned by this Corp card. */
  runnerTraceCreditStep?: number
  noSecretTwo?: true
  advanceIcePool?: true
  counterOnScore?: true
  /** First install of the turn offers an immediate same-type install. */
  installPair?: true
  remoteAccessCost?: number
  trashPerFacedown?: number
  installFacedown?: true
  firstNetSelect?: true
  replacePoolOnRez?: true
  returnRezzedForCredits?: true
  /** Once per turn, shared by programs and hardware. */
  firstToolDiscount?: number
  /** Discounts on this ice. They do not apply to the next layer. */
  rezPerAdvancement?: number
  /** One credit off per other unrezzed ice, or per rezzed ice of the given subtype. */
  discountPerIce?: { unrezzed: true } | { subtype: string }
  forfeitRezDiscount?: number | 'full'
  rezDiscountIfInstalled?: { side: Side; subtype: string; amount: number }
  strengthIfRig?: { subtype: string; amount: number }
  beforeTraceIncome?: number
  blocksFreshScoreUntilPurge?: true
  /** Runner penalties in the same order as the public partition masks. */
  splitPenalty?: { program?: true; core?: number; net?: number; clicks?: number }[]
  /** Recurring tax on playing or installing the named Runner print. */
  namePlayTax?: true
  namePlayReward?: number
  /** Free trash on access to the named Corp print. */
  nameAccessTrash?: true
  bottomAccess?: true
  virusTarget?: 'corp'
  /** The Runner sets a search price and loses that amount if the Corp declines. */
  pricedSearch?: true
  /** Search for up to two cards to add to HQ together. */
  pairedSearch?: true
  /** Optional advancement transfer between installed cards. */
  moveAdvance?: 'all' | 'ice'
  /** Offer a target, then a free quantity of counters on that target. */
  grantCounters?: 'advancement' | 'power'
  /** End the run unless the Runner takes a tag or pays per existing tag. */
  endOrTag?: { clickSub?: number }
  endOrTagCost?: true
  /** Pay to prevent a steal from a central pile. */
  denyCentralSteal?: number
  /** Choose a type of installed Runner cards to trash. */
  trashCategory?: { type: string; subtype?: string }[]
  /** Return an unrezzed Corp card to HQ after a score or steal. */
  returnUnrezzed?: true
  /** Recycle a subset from Archives and choose the next draw from the rest. */
  recycleAndStack?: true
  recycleToBottom?: true
  /** Reveal from HQ to earn credits and cycle this card on the following turn. */
  revealToCycle?: number
  /** Choose between filtering, rearranging, reinstalling ice and purging. */
  setupModes?: true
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
  psi?: 'endRun' | 'accessOnlySource' | 'repeatIce' | 'forceEncounter' | 'coreInsteadOfNet' | 'bonusAccessRD' | 'coreOrTag'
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
    | { kind: 'ambush'; cost: number; installedOnly?: true; tags?: number; base?: number; perAdvancement?: true; core?: true; net?: true; preventWithClicks?: true }
  access?: AccessHint
  /** Success income can pay steal costs. End income, including per access, cannot. */
  runIncome?: { funding?: number; success?: number; after?: number; perIce?: number; perAccess?: number }
  /** Entry tolls on the front (HQ) and reverse (remote). HQ success restores the front. */
  runEntry?: { hq: number; remote: number }
  firstBasicRunClicks?: number
  firstRunCredits?: number
  /** Per power counter on an upgrade in the attacked server. */
  powerToll?: { credits: number; clicks?: number; loseOnCentral?: true }
  endRunCounter?: 'agenda'
  runLane?: 'rd' | 'hq' | 'archives' | 'main'
  drawBeforeRun?: number
  maxIceRezzes?: number
  runsInSequence?: number
  skipsCentralAccess?: boolean
  freeAccessTrash?: 'firstHQ' | 'each'
  /** An optional install after a successful run, never a tool for crossing this ice. */
  runInstall?: { from: 'grip' | 'stack'; types: string[]; count: number; discount: number | 'accesses' }
  taggedProgramDiscountPerIce?: number
  trashFullyBroken?: string
  trashIceOnRun?: 'archivesCopy' | 'sacrificeStrength'
  firstEncounterEscape?: true
  increaseRunRez?: 'double' | 'bidFirst'
  /** Optional breach replacement. Each Corp credit lost pays gain credits to the Runner. */
  breachDrain?: { limit: number; gain: number; tags?: number }
  firstMarkedBreach?: number
  blocksAccessOnBreak?: true
  replaceBreach?: 'freeHeapProgram' | 'creditsForDrain' | 'clicksForHQTrash'
  removeIce?: 'forceRez' | 'derez' | 'corpChoice'
  breakerBankOnSuccess?: number
  /** An installed run ability that breaches HQ or R&D through another central. */
  alternateAccess?: { from: 'archives' | 'hq'; breach: 'rd' | 'hq'; changesSuccess?: true; bonus: number; threat?: number; clicks: number; tags?: number }
  /** Inspect up to this many cards from R&D for matching positive install costs, then access one. */
  matchCostLimit?: number
  allCentrals?: 'access' | 'trash' | 'reward'
  /** Tags delivered outside the printed ice subroutines. */
  runTag?: 'rez' | 'encounter' | 'passWithoutDecoder'
  /** Encounter adds one end-the-run subroutine per tag at this threat level. */
  stopPerTagAtThreat?: number
  spendTagToStopOtherServer?: true
  spendTagToTrashProgram?: true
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
  scoreDamage?: { base: number; perRunnerCopy?: true; perStolenAgenda?: true; type?: DamageType }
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
  /** First actions must all differ. Choose credits or a discounted new action immediately. */
  distinctReward?: { actions: number; credits: number; clicks: number }
  /** Single-target potential of an operation that places counters. */
  placeCounters?: { amount: number | 'payUpToTags'; olderTarget?: true; trashRezzed?: string }
  /** Basic advancement is restricted. Placement effects still work. */
  advanceAtPoints?: number
  scoreAtTurnStart?: true
  taggedScoreBonus?: number
  /** Short-term benefits or liabilities that distinguish equal-point scores. */
  scoreIncome?: { rezzedSubtype: string; credits: number }
  scoreDrainGrip?: { badPub: number }
  scoreHandSize?: { corpTagged: number; runner: number }
  scoreInstallsIce?: string
  scoreMeatOrTags?: { meat: number; tags: number }
  /** Maximum number of useful targets on score or while scored. */
  scoreTargets?: {
    kind: 'freeIce' | 'freeRoots' | 'badPub' | 'agendaCounters' | 'power' |
      'archives' | 'advanceIce' | 'addStop' | 'preventJack' | 'tutor' |
      'copyScore' | 'discountCopies' | 'scoreCopies' | 'installRemote' | 'iceInstall' |
      'heap' | 'strengthenIce' | 'advanceOther' | 'millStack' | 'addAssetSubtype'
    count: number | 'all'
    subtype?: string
  }
  scoreExcess?: { batch: number; above: number; effect: 'iceDiscount' | 'trashRig' }
  scoreCash?: { credits: number; badPub: number; optionalBatches?: number }
  advanceCash?: number
  scoredClicks?: number
  forfeitForTags?: number
  accessCash?: number
  claimWhenTagged?: true
  netOnCore?: number
  jackDamage?: number
  /** Runner credits on voluntarily jacking out, never on a forced stop. */
  jackIncome?: number
  /** Local net damage on any unsuccessful end, including a forced stop. */
  failedRunNet?: number
  /** Global meat damage if tagged when a successful run ends. */
  taggedSuccessMeat?: number
  accessTags?: number
  accessPlacement?: number
  /** Optional plays or installs from the top of R&D, trashing the rest. */
  useAndMill?: { count: number; type: 'ice' | 'operation' }
  removeResources?: { count: number | 'all'; subtype?: string; trace?: number }
  currentEffect?: 'identity' | 'installDiscard' | 'firstRunCost' | 'copyStolen' | 'core' | 'iceStrength' | 'traceOrder'
  /** Operation requires this board opportunity to be worth a click. */
  boardEffect?: 'purge' | 'reorderIce' | 'replaceIce' | 'addBarrierStop' | 'offerCentral' |
    'shutdown' | 'swapAgendas' | 'recoverCard' | 'recoverCopies' | 'installExposed'
  freeRezIce?: { subtype?: string; perTag?: true }
  installCards?: { count: number; archives?: true; subtype?: string; top?: number }
  removeBadPub?: { count: number; trashSubtype?: string[] }
  cashForHQ?: { credits: number; count?: number; trash?: true }
  incomePerIce?: number
  firstRemoteDraw?: number
  firstRezDrain?: { subtype: string; credits: number }
  searchIceCopyOnRez?: true
  playSubtypeOnScore?: string
  clicksUnlessGripTrash?: number
  reduceMemory?: number
  returnRunnerCards?: number
  refundFirstPlay?: true
  replaceHQ?: { draw: number; trash?: true }
  shuffleHQ?: number
  boostIce?: number
  sharedPayout?: { corp: number; runner: number }
  scoreTransferPerAdvance?: number
  sellRootPerCounter?: number
  /** Move this many advancements from one other card, or collect all of them. */
  transferAdvancements?: number | 'all'
  abilityTraceTag?: number
  /** The Corp loses its bank on score below this threshold. */
  scoreBankThreshold?: number
  /** An active card adds this much to the steal price. */
  stealTax?: { credits?: number; perCounter?: number }
  /** Search R&D and play a matching operation, paying its costs. */
  playFromDeck?: string
  recoverSubtype?: string[]
  fetchIce?: number
  /** Reduction of advancement requirements in this server while rezzed. */
  localScoreDiscount?: number
  /** Extra point per complete batch above the printed requirement. */
  overadvancePoints?: number
  /** A tagged Runner loses the credits in their pool. */
  drainTaggedCredits?: true
  /** Forfeit this many agendas, then replay another's when-scored ability. */
  forfeitReplayScore?: number
  /** Base strength of a trace that gives one tag per point of winning margin. */
  traceMarginTags?: number
  /** Effect of spending one scored agenda counter. */
  agendaAction?: { advance?: number; olderTarget?: true; clicks?: number; locksAdvance?: true; once?: true }
  /** Pool income, draws or clicks from one installed card's activation. */
  economyAction?: {
    clicks: number; credits: number; draw?: number; gainClicks?: number; mode?: string
    /** Limit the payout to stored credits, or add all stored credits to the payout. */
    fromCounters?: true; takeAll?: true; storesOnInstall?: number
    /** Trade one credit for one card per hosted power, then spend one power. */
    drawPerPower?: true
    repeat?: true; trash?: true
  }
  /** Immediate payout before any optional run. The extra click is lost only if still available. */
  refill?: { credits?: number; draw?: number; loseClick?: boolean }
  setCredits?: number
  drawToLimit?: true
  gripInstall?: { types: string[]; discount: number; count: number }
  topInstall?: { look: number; discount: number; type?: string }
  temporaryProgram?: true
  swapInstalled?: 'program' | 'hardware'
  exposeTrashRemote?: true
  revealHQ?: true
  addVirus?: number
  returnAfterTagRemoval?: number
  forfeitForBadPub?: number
  preventDamageOrBadPub?: number
  parityWager?: true
  runnerCurrent?: 'taxNonIce' | 'taxDraw' | 'blankIdentity' | 'limitIce' | 'weakenFirstIce' | 'taxRepeatScore' | 'handPerBadPub'
  drainCorp?: number
  sellGripPrograms?: { credits: number; max: number }
  addIceTypes?: string[]
  playStackRun?: true
  createEvents?: { id: string; copies: number }
  cycleGrip?: true
  drawBySacrifice?: { cards: number; draw: number }
  selectFromStack?: { look: number; take: number; cost?: number; freeSubtype?: string }
  stackBreakerSubtype?: string
  returnInstalled?: number
  chargeOnCentralSuccess?: number
  drainOnAdvance?: number
  /** Even an ordinary basic draw closes this card's play window. */
  firstAction?: true
  /** At hand-size discard, install one of these types at normal cost. */
  discardInstall?: readonly string[]
  /** Extra clicks on future turns, paid for with core damage on install. */
  extraClicks?: { clicks: number; coreDamage: number }
  /** This copy discounts the first program installed on each player's turn. */
  firstProgramDiscount?: number
  /** Install savings and extra cost of replaying a program from the heap. */
  programDiscount?: number
  /** Paid install from grip, in addition to the program's own cost. */
  paidProgramInstall?: number
  installHeapProgram?: true
  installHostedDiscount?: number
  oncePerTurnBreakClicks?: number
  markedBypass?: 'perSubroutine'
  declaredIceTypes?: readonly string[]
  followUpBreakCost?: number
  installFacedownFromStack?: number
  encounterStrengthLoss?: number
  runWithoutPrograms?: true
  extraClickForEndTag?: true
  replaceArchivesReturnTop?: true
  searchInstalledCopy?: 'hardware'
  /** Installation empties the credit pool, which sets the grip limit. */
  resetPoolForHandSize?: true
  breachOnScore?: string
  resourceTrashTax?: number
  blankOwnCard?: true
  utilityMemory?: number
  virusHost?: { maxMemory?: number }
  firstSuccessLookRD?: true
  /** Number of R&D successes needed for a start-of-turn peek. */
  peekAfterRD?: number
  clickExpose?: true
  revealDrawCost?: number
  removeArchives?: number
  damageInArchives?: true
  /** Install from grip instead of a breach. Trashing it later activates the effect. */
  replaceWithInstall?: { server: string; drawCorp?: number; discardHQ?: number; breach?: string }
  /** A strength bonus on just one attached breaker. */
  attachedStrength?: { amount: number; hostsBreaker?: true }
  subtypeMemory?: { subtype: string; amount: number }
  /** Installed engine that rewards running a particular card subtype. */
  enhancesSubtype?: string
  clickLossPerTurn?: number
  refundLostClick?: true
  clickForTagShield?: true
  clickForRDLook?: true
  /** Extra click on each turn except every Nth, when core damage is mandatory. */
  coreEveryTurns?: number
  firstProgramClick?: true
  firstHQMill?: number
  firstSuccessRevealHQ?: true
  scoreMill?: number
  creditsPerAgendaPoint?: number
  taxEventsAndOperations?: number
  tagForBadPub?: true
  creditsOnIceRezForPrograms?: number
  lossOnPurge?: number
  protectInstalledRig?: true
  forfeitFuelOnScore?: true
  forfeitReward?: number
  orderStack?: number
  thinInstalledCopies?: true
  trashExpose?: true
  reorderStackPerCredit?: number
  trashForRezTax?: number
  boostPerLink?: number
  exposeCount?: number
  drawBoth?: number
  heapDiscount?: number
  installHeapFaction?: string
  millVirusInstall?: true
  firstHQIncome?: number
  firstHQExpose?: true
  firstCentralCorpDraw?: number
  trashFirstOperationAccess?: true
  advanceIfNoSuccess?: number
  stealTagOrMeat?: { damage: number; tagChoice: number }
  trashCreditPool?: true
  denyOuterRez?: true
  heapInstallDraw?: number
  /** The scope of hosted credits on the rig. */
  runCredit?: 'any' | 'breaker' | 'hostBreaker'
  /** Run ability: load one credit per power and suffer core damage at run end. */
  powerRun?: number
  selfMeat?: number
  /** Choose one installed icebreaker at run start for this run's strength bonus. */
  chooseBreakerStrength?: number
  /** Until the end of the turn in which a breaker was installed. */
  onInstallBreakerStrength?: number
  /** First damage refill, or cards drawn when ice rezzes. */
  damageDraw?: number
  iceRezDraw?: number
  hostStrengthLoss?: number
  rezTax?: number
  cheapIceDemolition?: number
  centralSabotage?: true
  centralCycle?: true
  trashCentralIncome?: number
  trashFirstRD?: true
  trashInstalledForAccess?: true
  cycleHand?: true
  delayedRunReward?: number
  firstRunTrashDiscount?: number
  /** Score an installed card after accumulating this many power counters. */
  scoreWithPower?: number
  /** Automatic income, paid until the last hosted counter is spent. */
  counterPayout?: { credits: number; counter: 'power' | 'virus'; handPenalty?: number }
  stealBonus?: { credits: number; draw: number; fromHeap?: string }
  stealDrainsPool?: true
  strengthenSubtype?: string
  weakenInfected?: true
  trashToInfect?: true
  /** One click stores programs from the grip. Install one per turn at normal cost. */
  batchPrograms?: true
  /** Host one card to draw one. Trash to shuffle the stored cards back. */
  hostDrawLimit?: number
  /** Power counters that can be cashed out without a click on the Runner's turn. */
  powerIncome?: { initial: number; gain: number }
  /** Credits paid from hosted credits before the first click. */
  startPayout?: number
  /** Automatic income, possibly conditional on hand size or stored credit. */
  startIncome?: { credits: number; largerHQ?: true; stored?: true; drawWhenEmpty?: true; drawAtSurplus?: number }
  /** Discount when rezzing an eligible asset on this permanent host. */
  hostAssetDiscount?: number
  /** Costs at initiation and on passing each piece of ice on this server. */
  serverTax?: { credits?: number; perIce?: number; net?: number; lose?: number; orClick?: number; clicks?: number }
  /** Move an unrezzed root card to R&D before the Runner accesses it. */
  rescueOnSuccess?: true
  /** Runner gains these points when trashing this card on access. */
  pointsOnAccessTrash?: number
  runnerPointTax?: number
  /** Trigger on trash by the Runner, even if installed but unrezzed. */
  installedTrashNet?: number
  /** Agendas with these printed points must spend a turn installed. */
  slowScorePoints?: number
  // The first score of a title gives money and removes bad publicity.
  distinctScoreReward?: true
  // Archives steals remain unrestricted.
  oneStealPerTurn?: 'all' | 'nonArchives'
  sellRezzedIce?: number
  cashOutPerAdvance?: number
  rootStrength?: number
  rootTrace?: number
  /** Fixed trace that can end a run, with at most one earlier toll. */
  traceStop?: { base: number; prior?: { income: number } | { loseClick: true } }
  subTrace?: number
  rootTrash?: number
  /** What must be present in or protecting this server to use the upgrade. */
  supportsServer?: 'ice' | 'bioroid' | 'trace' | 'asset' | 'advance' | 'nextIce' | 'hostBioroid'
  rootRezDiscount?: number
  /** Successful trace on this server limits access to the upgrade itself. */
  restrictAccessTrace?: number
  noLocalBypass?: true
  localBreakCost?: number
  emptyPoolOnRunClick?: true
  successNet?: number
  lastClickCore?: number
  locksRemoteUntilHQ?: true
  installedTrashCost?: number
  rootAssetTrash?: number
  trashDiscount?: number
  trashPerHosted?: number
  forcedFirstTrash?: true
  millOnAccess?: number
  stealRequiresCopy?: true
  /** Additional payment to steal from this server (net damage precedes the steal). */
  serverSteal?: { credits?: number; clicks?: number; net?: number }
  localGripFee?: number
  trashRefund?: number
  stealNet?: number
  repeatEventCost?: number
  scoreOnAgendaAccess?: number
  recurringForIceRez?: true
  bioroidDiscountPerClick?: number
  firstRunnerActionIncome?: number
  newRemoteIncome?: number
  coreInsteadOfNet?: number
  accessAdvancesInstalled?: number
  drawDuringHQRun?: number
  /** Destroy this remote for a trace of base equal to the other cards trashed. */
  destroyRoomTrace?: number
  /** The other printed access option costs one point. */
  avoidPointTags?: { tagChoice: number; count: number }
  /** The front deals core damage on Runner turn end, then flips and forbids flatlines. */
  coreThenProtect?: number
  /** The Runner can spend clicks instead of credits to pass this upgrade. */
  approachToll?: { credits: number; clicks: number }
  /** Once a turn, end the run by trashing a rezzed card of this subtype here. */
  trashToStop?: string
  /** Pay this many cards from grip instead of the printed access trash cost. */
  trashWithGrip?: number
  /** Search for a breaker, with an immediate install after a successful run. */
  findBreaker?: true
  /** Core damage on install and signed change to maximum hand size. */
  selfCore?: number
  handLimit?: number
  endDrawBelowLimit?: true
  capacityPerPoint?: number
  runClickIncome?: number
  passiveCredits?: { amount: number; unusedMU?: number; successOrTrash?: true }
  handSizeFromCredits?: true
  coreStrength?: true
  /** Ambush before a steal, or a trigger after a nonwinning steal. */
  accessDamage?: { base: number; cost: number; kind?: 'ambush'; tags?: number; net?: true; installedOnly?: true; installedOrRD?: true; perAdvancement?: true; core?: true }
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
  stealCost?: { credits?: number; clicks?: number; trashProgram?: true; grip?: number }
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
  infectToBreak?: number
  eventStrength?: number
  initialCounters?: { power?: number; virus?: number }
  virusInstallBonus?: number
  /** Credits per permanent strength bought when installing this breaker. */
  onInstallStrengthCost?: number
  powerBreakTypes?: { types: string[]; initial: number }
  successfulBreakLoss?: number
  eventIceFace?: string
  stopOnRezUnless?: string
  /** Optional damage on rezzing a guard on the attacked server, before encounter. */
  rezDamage?: { net: number; trashHQ?: number }
  /** Derez another installed Corp card to lock this subtype's paid abilities for the turn. */
  rezLockClicks?: string
  /** Optional trash of an installed Runner card of this subtype. */
  rezTrash?: string
  encounterCredits?: number
  /** A subroutine moves the Runner to the outermost ice and derezzes this ice. */
  restartAndDerez?: true
  /** Active ice only. Passing does not imply encountering or fully breaking. */
  passIce?: { credits?: number; net?: number; tagAtGrip?: number; noAccessActionWithoutClick?: true;
    flipIfFullyBroken?: string; swap?: true }
  /** Runner program, even on an unrezzed host. Optional clicks return the program
   * to grip if any Runner click was already gained during a run this turn. */
  passHost?: { credits?: number; clicks?: number; returnOnRepeat?: true }
  breakRequires?: string
  gripPerBreak?: number
  advancedEncounterDamage?: number
  tollPerSub?: number
  loseClickOrEnd?: true
  strengthOnClickLoss?: number
  firstEncounterType?: string
  firstIceTax?: number
  subtypeStrength?: { subtype: string; amount: number }
  handPerCopy?: number
  derezBrokenIce?: true
  rdVirusScoreTaxAt?: number
  trashOnAccessVirus?: number
  shareVirus?: true
  survivesTrash?: true
  drainHQ?: number
  zeroTrace?: true
  approachExpose?: true
  punishPassUnrezzed?: true
  redirectMatchingIce?: true
  swapEncounter?: { subtype: string; cost: number }
  freeProgramSlots?: number
  hardwareProtectionCost?: number
  sacrificeForClicks?: number
  freeInstallPerPower?: true
  passPowerTagCost?: number
  /** Normal rez also costs one scored agenda. A free rez can bypass this. */
  forfeitToRez?: true
  noForfeit?: true
  /** Normal rez requires derezzing an ice of this subtype. */
  derezToRez?: string
  purgeOnRez?: true
  bypassDuringRun?: 'firstEncounter' | 'innermost'
  /** Add or subtract the size of the Runner's grip from the payout. */
  incomeFromGrip?: true | 'subtract'
  incomePerScoredTitle?: true
  /** Virus counters that change value before the Runner's first click. */
  virus?: {
    onSuccess?: 'central' | 'any' | 'rd' | 'hq'
    /** Spend one counter on any installed Runner card per strength or subroutine. */
    sharedBreak?: true
    growth?: number
    cashPerCounter?: number
    derezAt?: number
    weakensIce?: true
    /** When this hosted virus trashes ice at zero strength. */
    trashAtZero?: 'immediate' | 'encounter'
    drawCost?: number
  }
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
