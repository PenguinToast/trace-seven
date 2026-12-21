import type { CardAction, PlayEvent } from '../types.ts'
import { cardOrigin, originAction, projectOrigin, ruleOrigin, type ActionOrigin, type LogOrigin } from './logOrigin.ts'
import { basicSources as basic } from './actionTerms.ts'
import type { EventRef } from './transcript.ts'
import { currentActivity, settlingActivity, type Activity } from './effects.ts'
import * as L from './logMessages.ts'
import { systemSources } from '../heist/systems.ts'
import type { Advancement, ClickChange, ResourceChange, Side, View } from '../types.ts'
import type { Piece, Run } from './api.ts'
import type { Match } from './match.ts'
import { publicCard, type Viewer } from './projection.ts'
import { catalogKey, activePrint, type CardTitle } from './messages.ts'

const costs = {
  access: 'Access', install: 'Install', score: 'Score', rez: 'Rez', expend: 'Expend', play: 'Play', bank: 'Facedown card',
}
const abilities = { ...basic, ...systemSources }
export const abilitySource = (kind: string): kind is AbilityName => Object.hasOwn(abilities, kind)
export type AbilityName = keyof typeof abilities
export type HiddenCost = keyof typeof costs
export function basicSource(kind: string) {
  return Object.hasOwn(basic, kind) ? kind as keyof typeof basic : undefined
}

type Seat = Side | 'omni'
type CardName = { card: Piece; audience?: Seat; cost?: HiddenCost; slot?: string; action?: CardAction }
export type ResourceSource = AbilityName | CardName
type Name = string | (CardName & { print?: CardTitle })
type Cause = Name | Name[]
type Owner = Exclude<ResourceChange['owner'], number | undefined> | EventRef
type Entry = Omit<ResourceChange, 'source' | 'bank' | 'owner' | 'fundingAt' | 'fundingEvent'> & {
  source: Cause; bank?: Name; owner: Owner; funding?: EventRef
  origin?: LogOrigin
}
export type Charge = 'install' | 'rez' | 'play' | 'advance' | 'psi' | 'trace' | 'break'
type Pending = { purpose: Charge; card?: Piece; entries: Entry[] }
type BankAction = 'score' | 'install' | 'rez' | 'play' | 'click' | 'expire'
type ClickEntry = ClickChange & { pending?: Piece }

// A public installation remains the source even if the card subsequently
// moves into a hidden zone and receives a new private handle.
export function installedSource(card: Piece, slot = card.uid): CardName {
  return { card, slot }
}

function disclosed(name: CardName, viewer: Viewer) {
  return viewer === 'omni' || !name.audience || name.audience === viewer
}

// Receipts project later. A flip can change the face or the whole
// print during this input, even for a design with no numbered faces.
function snapshot(name: Name): Name {
  return typeof name === 'object' && !name.print
    ? { ...name, print: activePrint(name.card) } : name
}

// Mask before deduplicating. A payer may know a fee without learning
// how many hidden cards caused it. Distinct public designs can share a title.
function causeParts(source: Cause, viewer: Viewer, publicPrints?: CardTitle[]) {
  const visible = new Map<string, L.Message>()
  const add = (print: CardTitle) => visible.set('card:' + print.id + ':' + (print.face ?? 0), L.card(print))
  if (publicPrints) for (const print of publicPrints) add(print)
  for (const name of Array.isArray(source) ? source : [source]) {
    if (typeof name === 'object' && disclosed(name, viewer)) {
      add(name.print ?? activePrint(name.card))
    } else {
      const text = typeof name === 'string' ? name : name.cost ? costs[name.cost] : 'Card ability'
      visible.set(text, L.msg(catalogKey(text)))
    }
  }
  return [...visible.values()]
}

function causeMessage(source: Cause, viewer: Viewer) {
  return L.join(causeParts(source, viewer), ' + ')
}

export function attribution(cause?: Cause, viewer: Viewer = 'spectator', publicPrints?: CardTitle[]) {
  return cause || publicPrints ? causeParts(cause ?? [], viewer, publicPrints).filter(m => m.key === '@card') : []
}

function singleCard(cause?: Cause) {
  const source = Array.isArray(cause) ? (cause.length === 1 ? cause[0] : undefined) : cause
  if (typeof source === 'object') return source
}

function publicIdentity(source?: CardName) {
  if (source && !source.audience && source.card.zone === 'identity') return source.card.id
}

type Receipts = Pick<View, 'resources' | 'advancements' | 'clickChanges'>

// One input can pay a cost, yield to nested reactions, then resume the
// original ability. The source stays in scope through nested effects. Only the
// changes since the last input are retained, independently of the log.
export class Resources {
  private restored?: Partial<Record<Viewer, Receipts>>
  private entries: Entry[] = []
  private placements: (Advancement & { audience?: Seat })[] = []
  private clicks: ClickEntry[] = []
  current?: Name
  // Only the current decision can claim an unannounced debit. If the
  // game pauses first, its bank line or standalone payment is final.
  private launches = new Map<Piece, Entry>()
  private starts = new WeakMap<Run, EventRef>()
  private ends = new WeakMap<Run, EventRef>()
  private pending: Pending[] = []
  private included = new Map<Activity, Entry[]>()
  private boosts = new Map<Activity, EventRef>()
  private anchors = new Map<Piece, Partial<Record<BankAction, EventRef>>>()
  private board: Match

  constructor(board: Match) {
    this.board = board
  }

  // Only the just-completed decision owns these receipts. The saved
  // projections already contain each viewer's exact disclosures.
  restore(viewer: Viewer, { resources, advancements, clickChanges }: Receipts) {
    (this.restored ??= {})[viewer] = { resources, advancements, clickChanges }
  }

  reset() {
    this.restored = undefined
    this.launches.clear()
    this.starts = new WeakMap()
    this.ends = new WeakMap()
    this.pending.length = 0
    this.included.clear()
    this.boosts.clear()
    this.anchors.clear()
    this.entries.length = 0
    this.placements.length = 0
    this.clicks.length = 0
  }

  click(side: Side, before: number, amount: number, card: Piece | null) {
    const change: ClickEntry = { side, before, amount }
    if (card && Math.abs(amount) > 1) {
      change.source = { uid: card.uid, id: card.id }
      // A Double can pay before it leaves the hand. Never expose that
      // card unless this very copy has become public by projection time.
      if (!publicCard(card)) change.pending = card
    }
    this.clicks.push(change)
  }

  clickChanges(viewer: Viewer, all: boolean): ClickChange[] | undefined {
    if (!this.clicks.length) return this.restored?.[viewer]?.clickChanges?.slice()
    const changes = this.clicks.map(({ side, before, amount, source, pending }) =>
      source && (!pending || (pending.uid === source.uid && publicCard(pending)))
        ? { side, before, amount, source } : { side, before, amount })
    return all || changes.some(c => c.source) ? changes : undefined
  }

  // Snapshot the source at placement. Moving it later can change its
  // handle and visibility. Only installed cards have public facedown slots.
  placement(uid: string, amount: number, source: Piece | 'pool') {
    if (source === 'pool') {
      this.placements.push({ uid, amount, source })
      return
    }
    const audience = this.board.sourceAudience(source)
    if (source.zone === 'installed' || (!audience && source.zone !== 'deck' && source.zone !== 'hand'))
      this.placements.push({ uid, amount, audience, source: { uid: source.uid, id: source.id } })
    else this.placements.push({ uid, amount })
  }

  advancements(viewer: Viewer): Advancement[] | undefined {
    if (!this.placements.length) return this.restored?.[viewer]?.advancements?.slice()
    return this.placements.map(({ uid, amount, source, audience }) => {
      if (!source) return { uid, amount }
      if (source === 'pool') return { uid, amount, source }
      const visible = viewer === 'omni' || !audience || viewer === audience
      return { uid, amount, source: visible ? { ...source } : { uid: source.uid } }
    })
  }

  // Capture before the card moves. Only a public installation or a
  // public play, identity or score-area card has a usable copy handle.
  private namedOrigin({ card, slot, audience, print, action }: Exclude<Name, string>) {
    const known = !audience && (card.zone === 'identity' || card.zone === 'scored' ||
      card.marks.resolving && card.zone === 'other')
    const origin = cardOrigin(print ?? activePrint(card), audience, action?.uid ?? slot ?? (known ? card.uid : undefined))
    if (action && origin.visible.uid) origin.action = action
    else if (known && origin.visible.id === card.id && origin.visible.uid === card.uid) {
      if (card.playAction) origin.action = card.playAction
      if (card.playEntry) origin.play = card.playEntry
    }
    return origin
  }

  cardOrigin(source: Piece) {
    const name = this.card(source)
    // An installed slot is stable even while its print is private. The
    // audience mask still removes both from unauthorized views.
    if (source.zone === 'installed') name.slot = source.uid
    return this.namedOrigin(name)
  }

  // A direct effect can name its own source after a trash cost. Keep
  // the original public installation, never the card's new private handle.
  effectOrigin(source: Piece) {
    const name = this.current
    if (typeof name === 'object' && name.card === source && !name.audience && (name.slot || name.action))
      return this.namedOrigin(name)
    return this.cardOrigin(source)
  }

  logOrigin(name: Cause | undefined = this.current): LogOrigin {
    if (Array.isArray(name)) {
      const parts = name.flatMap(part => typeof part === 'object' ? [this.namedOrigin(part)] : [])
      if (parts.length) return parts
    } else if (typeof name === 'object') {
      return this.abilityOrigin(name)
    }
    return ruleOrigin(this.board.ruleOrigin)
  }

  // A basic action targets the incoming card. An effect that granted
  // the same action belongs to the granting ability, even if concealed.
  actionOrigin(kind: string, target?: string): LogOrigin {
    return this.grantingAction(target) ?? ruleOrigin(kind)
  }

  get action() {
    const name = this.current
    if (typeof name === 'object' && !name.audience) return name.action ?? name.card.playAction
  }

  // Freeze the granting ability before a nested cost or reaction can
  // move its source. An installed ability has no play ordinal.
  grantingAction(target?: string): ActionOrigin | undefined {
    const name = this.current
    if (typeof name === 'object' && name.card.uid !== target) return this.abilityOrigin(name)
  }

  private abilityOrigin(name: Exclude<Name, string>): ActionOrigin {
    const entry = this.board.firingEntry(name.card)
    return entry ? { entry, action: name.action } : this.namedOrigin(name)
  }

  begin(source?: ResourceSource) {
    this.current = typeof source === 'string' ? abilities[source] : source
  }

  card(p: Piece, cost?: HiddenCost): CardName {
    const audience = this.board.sourceAudience(p)
    if (audience) return { card: p, audience, cost }
    // A trash trigger can add a public slot below. Omit private fields so
    // its source has the same shape before and after a save.
    return p.installedOrEncountered && publicCard(p) ? installedSource(p) : { card: p }
  }

  // Each invocation owns its reference. Two activations of one copy
  // can be live at once. Neither a passive modifier nor a card payment
  // implicitly starts another activation.
  ability(p: Piece, cost?: HiddenCost) {
    const name = this.card(p, cost)
    if (name.audience || cost || p.marks.resolving) return name
    // A rezzed card that reacts to its own trash kept its public handle.
    if (p.zone === 'discard' && p.marks.wasRezzed) name.slot = p.uid
    if (name.slot || p.zone === 'scored' || p.zone === 'identity') name.action = this.board.cardAction(p, 'ability')
    return name
  }

  repeatActivation(p: Piece) {
    const name = this.current
    if (typeof name === 'object' && name.card === p && name.action) name.action = this.board.cardAction(p, 'ability')
  }

  // A nested operation temporarily becomes the source of its own draws
  // and choices. Use the audience captured before the ability resolves.
  get publicSource() {
    return this.publicOrigin()?.id
  }

  publicOrigin(source?: Piece) {
    const name = source ? this.cause(source) : this.current
    if (typeof name === 'object' && !name.audience) return name.card
  }

  // Ordinary installs and rezzes can scope the action to the incoming
  // card. Only another public ability can be named as granting the action.
  grantedBy(target: Piece) {
    const source = this.publicOrigin()
    return source !== target ? source : undefined
  }

  cause(p: Piece): Name {
    return typeof this.current === 'object' && this.current.card === p ? this.current : this.card(p)
  }

  private sources(source?: Piece | Piece[]) {
    return Array.isArray(source) ? source.map(p => this.cause(p)) : source ? this.cause(source) : this.current
  }

  // A bid or prevention can name a different card from the active effect.
  // A play or firing subroutine belongs only to the same public copy.
  private publicCardOrigin(source: { id: string; uid?: string }) {
    const active = this.publicOrigin()
    if (active?.id === source.id && active.uid === source.uid) {
      const origin = this.grantingAction()
      if (origin && ('entry' in origin || origin.play || origin.action)) return origin
    }
    return cardOrigin(source, undefined, source.uid)
  }

  eventOrigin(event?: PlayEvent): LogOrigin {
    switch (event?.kind) {
      case 'score':
        // Some installed abilities score their own source.
        if (this.action?.kind === 'ability' && this.action.uid === event.uid)
          return this.logOrigin()
        return this.actionOrigin('score', event.uid)
      case 'play':
        return this.actionOrigin('play', event.uid)
      case 'successfulRun':
        return ruleOrigin('run')
      case 'steal':
        return ruleOrigin('steal')
      case 'prevent':
      case 'psi':
      case 'trace':
        return this.publicCardOrigin(event)
      case 'run': {
        if (event.start) return event.start.sourceId
          ? cardOrigin({ id: event.start.sourceId }, undefined, event.start.sourceUid) : ruleOrigin('run')
        const source = event.break?.source ?? event.replacement?.source
        if (source) return this.publicCardOrigin(source)
        break
      }
    }
    return this.logOrigin()
  }

  originOf(source?: Piece | Piece[]) {
    return this.logOrigin(this.sources(source))
  }

  attribution(source?: Piece | Piece[], publicPrints?: CardTitle[]) {
    return attribution(this.sources(source), 'spectator', publicPrints)
  }

  // Costs can resolve before the card becomes public. Disclose only
  // that cost, in this input, when the corresponding action succeeds.
  publish(p: Piece, cost: HiddenCost) {
    const reveal = (name: Name) => {
      if (typeof name !== 'string' && name.card === p && name.cost === cost)
        name.audience = undefined
    }
    if (this.current) reveal(this.current)
    for (const entry of this.entries) {
      if (Array.isArray(entry.source)) entry.source.forEach(reveal)
      else reveal(entry.source)
    }
  }

  // Launch credits can pay a toll before the server is announced. A
  // declined run has no start entry and leaves the load independent.
  launch(card: Piece, entry: Entry) {
    this.launches.set(card, entry)
  }

  // Launch costs precede the run. Triggered deposits follow it, sometimes
  // on a different card. Both can refer to this run within the decision.
  started(run: Run, owner: EventRef) {
    this.starts.set(run, owner)
    const card = run.source
    if (!card) return
    const entry = this.launches.get(card)
    if (entry) entry.owner = owner
    this.launches.delete(card)
  }

  runStart(run?: Run): Owner {
    return run && this.starts.get(run) || 'bank'
  }

  endRun(run: Run, owner: EventRef) {
    this.ends.set(run, owner)
  }

  expire(run: Run) {
    this.record(this.ends.get(run) ?? 'unannounced', 'runner', 'runCredits', -run.credits, 'Run ends', { reason: 'expired' })
  }

  anchor(card: Piece, action: BankAction, owner: EventRef) {
    const anchors = this.anchors.get(card) ?? {}
    anchors[action] = owner
    this.anchors.set(card, anchors)
  }

  bankOwner(card: Piece, action?: BankAction): Owner {
    return action && this.anchors.get(card)?.[action] || 'bank'
  }

  // The payer can be an entirely different card. Match the transaction
  // target by object identity, including across an install changing its uid.
  claim(owner: EventRef, purpose: Charge, card?: Piece) {
    const index = this.pending.findLastIndex(p => p.purpose === purpose && p.card === card)
    if (index < 0) return
    const [charge] = this.pending.splice(index, 1)
    for (const entry of charge.entries) {
      entry.owner = owner
      // Only a completed play can make the payer's original cost public.
      if (purpose === 'play' && card?.playAction) entry.action = card.playAction
    }
  }

  // At a decision boundary only a suspended rule can still owe a caption.
  get pendingPaymentResults() {
    return this.included.keys()
  }

  // Only the resolving action can attach its own included cost. A pause
  // may have already published that payment in the preceding decision.
  claimIncluded(owner: EventRef) {
    const action = settlingActivity()
    const entries = action && this.included.get(action)
    if (!entries) return
    this.included.delete(action)
    for (const entry of entries) entry.owner = owner
  }

  boostPayment() {
    const action = settlingActivity()
    return action && this.boosts.get(action)
  }

  paymentEntries() {
    const entries: Entry[] = []
    return {
      spend: (side: Side, used: number, cause: Cause | undefined, payer: 'run' | 'pool' | Piece) => {
        const kind = payer === 'pool' ? 'credits' : payer === 'run' ? 'runCredits' : 'storedCredits'
        const entry = this.record('payment', side, kind, -used, cause ?? 'Payment', {
          bank: typeof payer === 'object' ? payer : undefined, reason: 'paid',
        })!
        entries.push(entry)
        return (owner: EventRef) => { entry.funding = entry.owner = owner }
      },
      announce: (owner: EventRef, boost: boolean) => {
        for (const entry of entries) entry.owner = owner
        const action = currentActivity()
        if (boost && action) this.boosts.set(action, owner)
      },
      included: (card?: Piece) => {
        const action = currentActivity()
        // Breaking can resolve through another choice of subroutines.
        if (action && 'mechanic' in action.owner && action.owner.mechanic === 'breaker')
          this.pending.push({ entries, purpose: 'break', card })
        else if (action) {
          if (this.included.has(action)) throw Error('Unclaimed included payment')
          this.included.set(action, entries)
        }
      },
      defer: (purpose: Charge, card?: Piece) => this.pending.push({ entries, purpose, card }),
    }
  }

  moved(card: Piece, owner: EventRef) {
    const entry = this.entries.findLast(e => e.owner === 'movement' && singleCard(e.bank)?.card === card)
    if (entry) entry.owner = owner
  }

  record(owner: Owner, side: Side, kind: ResourceChange['kind'], amount: number, source?: Cause,
    { bank, reason }: { bank?: Piece; reason?: ResourceChange['reason'] } = {}) {
    if (!amount) return
    const account = bank && this.card(bank, 'bank')
    // Capture the public account on every change, before it can empty
    // or move. Loads and refills can affect several identical copies.
    const bankUid = publicCard(bank) ? bank.uid : undefined
    const cause = source ?? this.current ?? account ?? 'Card ability'
    const entry: Entry = {
      origin: typeof owner === 'string' ? this.logOrigin(this.current ?? singleCard(cause)) : undefined,
      action: this.action,
      owner, side, kind, amount, source: Array.isArray(cause) ? cause.map(snapshot) : snapshot(cause),
      bank: account && snapshot(account), bankUid, reason,
    }
    this.entries.push(entry)
    return entry
  }

  // Use the same snapshot for the public log and the receipt. An ability
  // can trash its source, expose it or move it into a private zone mid-flow.
  poolChange(side: Side, amount: number, from?: Piece | string) {
    if (!amount) return
    const source = snapshot(typeof from === 'object' ? this.cause(from) : from ?? this.current ?? 'Card ability')
    const visible = typeof source === 'object' && !source.audience ? source : undefined
    const origin = this.logOrigin(source)
    // Scored agendas and public cards with a credit balance can pay
    // from their own reserve without occupying an installed slot.
    const bank = visible?.card
    const slot = visible?.slot ?? (bank && (bank.zone === 'scored' ||
      bank.counters.credit !== undefined && publicCard(bank)) ? bank.uid : undefined)
    const entry: Entry = { origin, side, kind: 'credits', amount, source, sourceUid: amount > 0 ? slot : undefined, owner: 'unannounced' }
    this.entries.push(entry)
    return {
      origin, name: visible && (visible.print ?? activePrint(visible.card)),
      announce: (owner: EventRef, activation?: 'refund' | 'credit' | 'system') => {
        entry.owner = owner
        if (activation) entry.activation = activation
        return owner
      },
    }
  }

  costMessage(side: Side, purpose: string, target?: Piece, fees?: Piece[]) {
    const cause = this.payment(purpose, target, fees)
    return cause ? causeMessage(cause, side) : undefined
  }

  payment(purpose: string, target?: Piece, fees?: Piece[]): Cause | undefined {
    if (fees?.length) return fees.map(p => this.card(p, 'access'))
    if (!target) return this.current
    if (purpose === 'install') {
      // A previously known card (e.g. in Archives) may be installed
      // facedown. Never identify the new card from its old zone.
      if (target.owner === 'corp')
        return { card: target, audience: 'corp', cost: 'install' }
      return this.card(target, 'install')
    }
    if (purpose === 'rez') return this.card(target, 'rez')
    if (purpose === 'play') return this.card(target, 'play')
    if (purpose === 'trash') return this.card(target, 'access')
    return this.current ?? this.card(target)
  }

  project(viewer: Viewer): ResourceChange[] | undefined {
    if (!this.entries.length) return this.restored?.[viewer]?.resources?.map(entry => ({ ...entry }))
    return this.entries.map(({ side, kind, amount, source, sourceUid, bank, reason, bankUid, owner, funding, activation, action: invoking, origin: captured }) => {
      // Use the same disclosure snapshot as the caption. A combined fee
      // can have one visible title and still represent several cards.
      const sourceMessage = causeMessage(source, viewer)
      const bankMessage = bank && causeMessage(bank, viewer)
      const origin = singleCard(source)
      const link = typeof owner === 'object' ? { entry: owner } : captured
      const cause = link && projectOrigin(link, viewer)
      const action = cause?.kind === 'hidden' ? undefined : originAction(link) ?? invoking ?? originAction(captured)
      const identity = publicIdentity(origin)
      const slot = kind === 'tags' || kind === 'badPub' ? origin?.slot : sourceUid
      return {
        side, kind, amount, ...(cause && { cause }), ...(action && { action }),
        owner: typeof owner === 'object' ? owner[viewer] : owner ?? 'legacy',
        ...(funding && { fundingAt: funding[viewer] }),
        ...(funding?.events && { fundingEvent: funding.events[viewer] }),
        ...(activation && { activation }),
        source: L.english(sourceMessage), sourceMessage,
        ...(origin && disclosed(origin, viewer) && { sourceId: origin.print?.id ?? origin.card.id }),
        ...(identity && { identity }),
        ...(slot && { sourceUid: slot }),
        ...(bankMessage ? { bank: L.english(bankMessage), bankMessage } : {}),
        ...(reason && { reason }),
        ...(bankUid && { bankUid }),
      }
    })
  }
}
