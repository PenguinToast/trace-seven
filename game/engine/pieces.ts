import { appendLabel, english, labeled, msg, type Message } from './messages.ts'
import * as L from './logMessages.ts'
import type { PrivateCard } from './logOrigin.ts'
import type { DamagePrevention, DamageType, Side } from '../types.ts'
import { duringRun, type Game, registry, type Piece, type Option, type Flow } from './api.ts'
import type { RegisteredDefinition } from './publicQuestion.ts'
import { cards } from '../catalog.ts'

// Media Blitz keeps the operation as the source of each copied ability.
// A matched trigger can still refer to its previous instance after a
// zone change, so look up the agenda from the marks of that occurrence.
export function copiedAgenda(p: Piece, marks = p.marks) {
  if (!registry[p.id].copiesAgendaText || !marks.resolving) return
  const key = Object.keys(marks).find(t => t.startsWith('copiedAgenda:'))
  const id = key?.slice('copiedAgenda:'.length)
  if (id && cards[id]?.type === 'agenda') return id
}

export const def = (p: Piece): RegisteredDefinition => {
  const d = registry[p.id]
  if (p.marks.muted || !printed(p)) return {}
  if (d.copiesAgendaText && p.marks.resolving) return registry[copiedAgenda(p) ?? p.id] ?? d
  if (p.host?.rezzed && !d.suppressHost && def(p.host).suppressHosted) return {}
  if (p.marks.suppressHost > 0) return { subs: d.printedSubs ?? d.subs }
  return d
}

export const canDerez = (p: Piece) => p.rezzed && !def(p).noDerez

// The same operation or event can be held as an ordinary card.
export function isHostedCondition(p: Piece) {
  return !!(p.host && p.zone === 'hosted' && p.faceup && !p.marks.storedCard && registry[p.id].hostedCondition)
}

// A faceup copy of a condition card in storage would otherwise look
// identical to one attached by its own play. Moving resets these marks.
export function noteStorage(g: Game, p: Piece) {
  if (g.timingVersion >= 12 && isHostedCondition(p) && registry[p.host!.id].hosts?.installed === false)
    p.marks.storedCard = 1
}

// Some effects issue their own derez receipt or resolve multiple derezzes
// before the first reaction. Keep card state and attribution consistent.
export function setDerezzed(g: Game, target: Piece, actor?: Side) {
  if (!canDerez(target)) return
  def(target).releaseTarget?.(g, target)
  target.rezzed = false
  // "First time" includes derezzes before the observer entered play.
  // Keep each ice's own ordinal when several are derezzed together.
  if (target.card.type === 'ice' && (g.deckIncludes('runner', d => !!d.tracksRunnerDerez) ||
      g.activeCards('runner').some(p => def(p).tracksRunnerDerez))) {
    if (actor === 'runner') g.flags.runnerDerezzes = (g.flags.runnerDerezzes || 0) + 1
    target.marks.runnerDerez = actor === 'runner' ? g.flags.runnerDerezzes : 0
  }
}

// An as-if permission expands install choices only. The card never
// actually enters the grip and keeps its original zone for costs and triggers.
export function gripForInstall(g: Game) {
  const { identity, hand, discard } = g.runner
  const fromHeap = def(identity).mod?.heapAsHand
  return fromHeap ? hand.concat(discard.filter(p => g.mod('heapAsHand', p))) : hand
}

export function programLocked(g: Game, p: Piece, exemptFromPaidLock = false) {
  if (def(p).programUse?.allowed(g, p) === false) return true
  if (!exemptFromPaidLock && g.run && p.owner === 'runner' && p.zone === 'installed' &&
      g.mod('lockNonBreakerAbilities', p)) return true
  return !!(g.run?.flags['noUse:' + p.uid] || g.run?.flags.noPrograms && p.card.type === 'program')
}

export function immuneToTrash(p: Piece) {
  return p.rezzed && !!def(p).immuneToTrash
}

// Matches from before pool 5 gave the Runner a few Corp-only agenda
// bonuses. Preserve their totals and paid abilities across cold loads.
export function runnerScoreActive(g: Game, d: RegisteredDefinition) {
  return !!d.stolenActive || (g.cardPoolVersion < 5 && !!d.legacyStolenActive)
}

export function canAdvance(p: Piece) {
  const d = def(p)
  return p.card.type === 'agenda' || !!d.advanceable && (!d.advanceRezzedOnly || p.rezzed) && (!d.advanceUnrezzedOnly || !p.rezzed)
}

// Moving an installed card preserves counters and transfers its static effect.
export function attachInstalled(p: Piece, host: Piece) {
  if (registry[p.id].suppressHost) {
    if (p.host?.marks.suppressHost) p.host.marks.suppressHost--
    host.marks.suppressHost = (host.marks.suppressHost ?? 0) + 1
  }
  p.host = host
}

// Rez already makes a Corp card visible. Only an independent reason to
// show its face should survive a derez, including on a prebuilt board.
export const installsFaceup = (p: Piece) => p.owner === 'runner' || !!def(p).faceup

// An inactive native ability (e.g. below Threat 4) never triggers. Its
// existence must agree across Smart stops, ordering and interrupts.
export function encounterAbility(g: Game, ice: Piece) {
  const d = def(ice)
  return d.encounter && d.when?.encounter?.(g, ice, ice) !== false ? d.encounter : undefined
}

export const discountTarget = (g: Game, t: Piece, q: Piece) =>
  q !== t && def(t).canDiscountWith?.(g, t, q) !== false

export function trashDiscount(g: Game, t: Piece) {
  if (t.owner !== 'runner' || t.marks.declinedTrashDiscount) return
  for (const source of g.rig) {
    const rule = def(source).discountByTrash
    if (!rule || !rule.available(g, source, t) || !g.activeCards('runner').includes(source)) continue
    if (g.runner.hand.some(q => discountTarget(g, t, q))) return { source, rule }
  }
}

// Price a decline with the same restrictions as the resumed play or install.
export function canDeclineTrashDiscount(g: Game, t: Piece, discount?: number) {
  t.marks.declinedTrashDiscount = 1
  try {
    return discount === undefined ? g.canPlay(t) : g.canInstall(t, discount)
  } finally {
    delete t.marks.declinedTrashDiscount
  }
}

// Trashing from the grip can fund payment before the play or install.
// Count that income for eligibility only, never as a price reduction.
export function discountFunding(g: Game, t: Piece, discountable = Infinity) {
  const discount = trashDiscount(g, t)
  if (!discount) return 0
  const income = Math.max(0, ...g.runner.hand.map(q => discountTarget(g, t, q) ? def(q).gainOnGripTrash ?? 0 : 0))
  return Math.min(discount.rule.amount, discountable) + income
}

// CR 8.1.4. This exception applies only to installed Runner cards.
// Uninstalled hosted cards and unrezzed Corp cards keep their characteristics.
export const printed = (p: Piece) =>
  p.owner === 'runner' && p.zone === 'installed' && !p.faceup ? undefined : p.card

export const reverseIdentity = (p: Piece) =>
  p.marks.face ? registry[p.id]?.reverseIdentity : undefined

export function hasPrintedType(p: Piece | undefined, type: string) {
  const card = p && printed(p)
  return card?.type === type || !!p && sub(p, type)
}

export const sub = (p: Piece, t: string) => !!(reverseIdentity(p) ?? printed(p))?.subtypes.includes(t)
export const title = (p: Piece) => p.card.title
// Resolved prevention by a public card may leave no balance or zone change.
export function prevented(g: Game, p: Piece, effect: L.Message, side = p.owner, result?: 'endRun' | 'encounter' | DamagePrevention,
  origin?: PrivateCard) {
  const uid = origin?.visible.uid ?? p.uid
  return g.report({ kind: 'prevent', side, id: p.id, uid, effect: L.english(effect), effectMessage: effect,
    ...(typeof result === 'string' ? { intercept: result } : result && { damage: result }) },
    L.source(p, effect), undefined, undefined, origin)
}
// A payment on a Corp card can cancel the hit before a damage window
// opens. Preserve both kinds of prevention on their existing public event.
export function preventedDamage(g: Game, p: Piece, type: DamageType, amount: number, remaining?: number, origin?: PrivateCard) {
  const effect = L.text('Prevented {damage}', { damage: L.damage(amount, type) })
  return prevented(g, p, remaining === 0 ? L.join([L.msg('No hit'), effect]) : effect,
    remaining === undefined ? 'runner' : p.owner, { type, prevented: amount, remaining: remaining ?? 0 }, origin)
}
export function preventRunEnd(g: Game, p: Piece, source?: Piece) {
  g.run!.preventEnd = p.id
  // wouldEndRun only supplies a source when both sides can see it.
  const effect = source ? L.text('Prevented {card} from ending the run', { card: L.card(source) }) : L.msg('Prevented the run from ending')
  prevented(g, p, effect, p.owner, 'endRun')
}
// CR 6.2.1. Hosted ice may be installed, and ice in Archives can refer
// to a server. Only an actual member of a server's ice row has a position.
export function icePosition(g: Game, p: Piece) {
  const site = g.servers.find(s => s.id === p.server)
  if (!site) return
  const index = site.ice.indexOf(p)
  if (index >= 0) return { site, index }
}

export function accessOrigin(p: Piece) {
  if (p.zone === 'installed') return p.server
  if (p.zone === 'hand') return 'hq'
  if (p.zone === 'deck' || p.marks.setAsideRD) return 'rd'
  if (p.zone === 'discard') return 'archives'
}
export function action(kind: string, label: import('./messages.ts').Message, p?: Piece, exec?: () => Flow, server?: string): Option {
  return { kind, ...labeled(label), ...(p ? { id: p.id, card: p.uid } : {}), exec, ...(server ? { server } : {}) }
}

// Use words in instructions and the match log. Compact quotes use the credit symbol.
export function creditText(n: number, type?: 'stealth') {
  return n + (type ? ' stealth' : '') + (n === 1 ? ' credit' : ' credits')
}

export function clickText(n: number) {
  return n + (n === 1 ? ' click' : ' clicks')
}

// Build the label and its machine-readable quote from a single price.
// The actual payment belongs to the resolving effect.
export function priced(option: Option, cost: number | null) {
  option.creditCost = cost
  appendLabel(option, msg('{0}₡', cost ?? 'X'))
  return option
}

export function warn(option: Option, warning: Message) {
  option.secondary = true
  option.playWarningMessage = warning
  option.playWarning = english(warning)
}

// Only the named modifiers on a trashed snapshot remain in force.
export function modifierSources(g: Game, key: string, side?: Side) {
  const list = g.activeCards(side)
  if (g.run?.persistent && duringRun(g))
    for (const p of g.run.persistent)
      if ((!side || p.owner === side) && def(p).persistent?.mod?.includes(key)) list.push(p)
  return list
}
