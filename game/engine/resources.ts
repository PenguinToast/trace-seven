import * as L from './logMessages.ts'
import { systemSources } from '../heist/systems.ts'
import type { Advancement, ClickChange, ResourceChange, Side } from '../types.ts'
import type { Piece } from './api.ts'
import type { Match } from './match.ts'
import { publicCard, type Viewer } from './projection.ts'
import { title } from './pieces.ts'

const costs = {
  access: 'Access', install: 'Install', score: 'Score', rez: 'Rez', expend: 'Expend', play: 'Play', bank: 'Facedown card',
}
const basic = {
  credit: 'Gain credit', 'remove-tag': 'Remove tag', advance: 'Advance', 'trash-resource': 'Trash resource', run: 'Run',
}
const abilities = { ...basic, ...systemSources }
export const abilitySource = (kind: string): kind is AbilityName => Object.hasOwn(abilities, kind)
export type AbilityName = keyof typeof abilities
export type HiddenCost = keyof typeof costs
export function basicSource(kind: string) {
  return Object.hasOwn(basic, kind) ? kind as keyof typeof basic : undefined
}

type Seat = Side | 'omni'
type CardName = { card: Piece; audience?: Seat; cost?: HiddenCost; slot?: string }
export type ResourceSource = AbilityName | CardName
type Name = string | CardName
type Cause = Name | Name[]
type Entry = Omit<ResourceChange, 'source' | 'bank'> & { source: Cause; bank?: Name }
type ClickEntry = ClickChange & { pending?: Piece }

// A public installation remains the source even if the card subsequently
// moves into a hidden zone and receives a new private handle.
export function installedSource(card: Piece, slot = card.uid): CardName {
  return { card, slot }
}

function disclosed(name: CardName, viewer: Viewer) {
  return viewer === 'omni' || !name.audience || name.audience === viewer
}

function label(name: Name, viewer: Viewer) {
  if (typeof name === 'string') return name
  return disclosed(name, viewer) ? title(name.card) : name.cost ? costs[name.cost] : 'Card ability'
}

// Mask before deduplicating. A payer may know a fee without learning
// how many hidden cards caused it. Reuse this projection for the prompt.
function causeMessage(source: Cause, viewer: Viewer) {
  const visible = new Map<string, L.Message>()
  for (const name of Array.isArray(source) ? source : [source]) {
    const text = label(name, viewer)
    visible.set(text, typeof name === 'object' && disclosed(name, viewer) ? L.card(text) : L.msg(text))
  }
  return L.join([...visible.values()], ' + ')
}

// Match log text is shared with spectators. Reuse the original visibility
// snapshot, even if the card has moved or changed face during resolution.
export function attribution(cause?: Cause, viewer: Viewer = 'spectator') {
  if (!cause) return []
  const names = new Set<string>()
  for (const name of Array.isArray(cause) ? cause : [cause]) {
    if (typeof name !== 'string' && disclosed(name, viewer)) names.add(title(name.card))
  }
  return [...names].map(L.card)
}

function singleCard(cause?: Cause) {
  const source = Array.isArray(cause) ? (cause.length === 1 ? cause[0] : undefined) : cause
  if (typeof source === 'object') return source
}

function publicIdentity(source?: CardName) {
  if (source && !source.audience && source.card.zone === 'identity') return source.card.id
}

// One input can pay a cost, yield to nested reactions, then resume the
// original ability. The source stays in scope through nested effects. Only the
// changes since the last input are retained, independently of the log.
export class Resources {
  private entries: Entry[] = []
  private placements: (Advancement & { audience?: Seat })[] = []
  private clicks: ClickEntry[] = []
  current?: Name
  private board: Pick<Match, 'sourceAudience'>

  constructor(board: Pick<Match, 'sourceAudience'>) {
    this.board = board
  }

  reset() {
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

  clickChanges(): ClickChange[] | undefined {
    if (!this.clicks.some(c => c.source)) return
    const changes = this.clicks.map(({ side, before, amount, source, pending }) =>
      source && (!pending || (pending.uid === source.uid && publicCard(pending)))
        ? { side, before, amount, source } : { side, before, amount })
    return changes.some(c => c.source) ? changes : undefined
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
    if (!this.placements.length) return
    return this.placements.map(({ uid, amount, source, audience }) => {
      if (!source) return { uid, amount }
      if (source === 'pool') return { uid, amount, source }
      const visible = viewer === 'omni' || !audience || viewer === audience
      return { uid, amount, source: visible ? { ...source } : { uid: source.uid } }
    })
  }

  begin(source?: ResourceSource) {
    this.current = typeof source === 'string' ? abilities[source] : source
  }

  card(p: Piece, cost?: HiddenCost): CardName {
    const audience = this.board.sourceAudience(p)
    if (!audience && p.zone === 'installed' && publicCard(p)) return installedSource(p)
    return { card: p, audience, cost: audience ? cost : undefined }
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

  get identitySource() {
    return publicIdentity(singleCard(this.current))
  }

  cause(p: Piece): Name {
    return typeof this.current === 'object' && this.current.card === p ? this.current : this.card(p)
  }

  attribution(source?: Piece | Piece[]) {
    return attribution(Array.isArray(source) ? source.map(p => this.cause(p)) : source ? this.cause(source) : this.current)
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

  record(side: Side, kind: ResourceChange['kind'], amount: number, source?: Cause,
    { bank, reason }: { bank?: Piece; reason?: ResourceChange['reason'] } = {}) {
    if (!amount) return
    const account = bank && this.card(bank, 'bank')
    // Capture the payer before it can empty or move. Public run events
    // also contribute to the temporary balance when loaded or cleared.
    const bankUid = publicCard(bank) && (reason === 'paid' || bank.card.type === 'event') ? bank.uid : undefined
    const sourceUid = !reason && amount < 0 ? account?.slot : undefined
    this.entries.push({
      side, kind, amount, source: source ?? this.current ?? account ?? 'Card ability',
      bank: account, bankUid, sourceUid, reason,
    })
  }

  // Use the same snapshot for the public log and the receipt. An ability
  // can trash its source, expose it or move it into a private zone mid-flow.
  poolChange(side: Side, amount: number, from?: Piece | string) {
    if (!amount) return
    const source = typeof from === 'object' ? this.cause(from) : from ?? this.current ?? 'Card ability'
    const visible = typeof source === 'object' && !source.audience ? source : undefined
    this.entries.push({ side, kind: 'credits', amount, source, sourceUid: amount > 0 ? visible?.slot : undefined })
    return visible && title(visible.card)
  }

  spent(side: Side, used: number, cause: Cause | undefined, payer: 'run' | 'pool' | Piece) {
    const kind = payer === 'pool' ? 'credits' : payer === 'run' ? 'runCredits' : 'storedCredits'
    this.record(side, kind, -used, cause ?? 'Payment', {
      bank: typeof payer === 'object' ? payer : undefined, reason: 'paid',
    })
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
    if (!this.entries.length) return
    return this.entries.map(({ side, kind, amount, source, sourceUid, bank, reason, bankUid }) => {
      // Use the same disclosure snapshot as the caption. A combined fee
      // can have one visible title and still represent several cards.
      const sourceMessage = causeMessage(source, viewer)
      const bankMessage = bank && causeMessage(bank, viewer)
      const origin = singleCard(source)
      const identity = publicIdentity(origin)
      const slot = kind === 'tags' || kind === 'badPub' ? origin?.slot : sourceUid
      return {
        side, kind, amount,
        source: L.english(sourceMessage), sourceMessage,
        ...(origin && disclosed(origin, viewer) && { sourceId: origin.card.id }),
        ...(identity && { identity }),
        ...(slot && { sourceUid: slot }),
        ...(bankMessage ? { bank: L.english(bankMessage), bankMessage } : {}),
        ...(reason && { reason }),
        ...(bankUid && { bankUid }),
      }
    })
  }
}
