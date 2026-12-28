import { rdFacedown, trashDestination } from './cardLoss.ts'
import { cardMotion, iceTypes, recordedMotion, signed, statFeedback, statLabel, statRange, statReasons, type NumericStat } from './statFeedback.ts'
import { catalogKey, opaque, appendLabel, cardAlias, cardMention, cardName, english, joinMessages as join, labeled, msg, named, serverName, serverSlot, statSource, type Message } from '../../engine/messages.ts'
import * as L from '../../engine/logMessages.ts'
import { agendaPointMessage, type Award } from './agendaFeedback.ts'
import { damageCalculationMessage } from './damageCalculation.ts'
import { drawnCards } from './drawFeedback.ts'
import { breakMessage, groupBreaks } from './breakFeedback.ts'
import { cards } from '../../catalog.ts'
import { boardEvents, boardReceipts, eventMessage } from '../../logEvents.ts'
import { eventByRef, eventPosition, eventRef, eventRewind } from '../../engine/eventWindow.ts'
import { movementOwner, resourceBank, trashOwner } from '../../engine/recordedLinks.ts'
import { hostChanges, hostedOwner } from './hosted.ts'
import { sides } from '../../protocol.ts'
import type { ActionLink, Advancement, BoardEvent, ClickChange, EventRef, Face, RunOutcome, Server, Side, StatChange, SubroutineBreak, View, VirusRemoval } from '../../types.ts'
import { counterOn } from '../../cardCounters.ts'
import { tokenKind } from '../cards/cardStats.ts'
import { canonicalSpelling, originalIdentityName, titleMessage } from '../cards/names.ts'
import { extraPile, type extraPiles, pileName } from './piles.ts'
import { subroutineChange, type SubroutineChange } from './subroutineChanges.ts'

type Pile = 'hand' | 'score' | 'discard' | keyof typeof extraPiles
type Target = Pile | 'card' | 'server' | 'mark' | 'deck' | 'clicks' | 'memory' | 'purge' | 'turn' | 'run' | 'mission'
export type CounterDelta = { kind: string; amount: number; stealthCredit?: true }
export type RootPower = { from: Face; viewer: Side; rezzedId?: string }
export type StrengthChange = { from: number; to: number }
export type ClickMotion = { from: number; to: number; effects?: ClickChange[] }
export type MemoryMotion = { from: number; to: number; oldLimit: number; limit: number; filled: boolean }
export type HandLimitMotion = { from: number; to: number; source?: { id: string; uid?: string }; damageEvent?: EventRef }
export type BoardChange = {
  archiveFacedown?: boolean
  inlineMessage?: Message
  labelMessage?: Message
  compactMessage?: Message
  logMessage?: L.StructuredLog
  side: Side
  target: Target
  uid?: string
  // The outer board surface is uid. Keep the exact hosted copy until
  // the animation can choose between the visible fan and its shared tab.
  hosted?: string
  server?: string
  label?: string
  compactLabel?: string
  played?: string
  playedEvent?: EventRef
  destination?: 'discard' | 'removed'
  break?: SubroutineBreak
  bypass?: boolean
  outcome?: RunOutcome
  bidResult?: boolean
  prevention?: boolean
  psi?: Extract<BoardEvent, { kind: 'psi' }>
  blockedSteal?: string
  award?: Award
  drawAt?: number
  logAt?: number
  movement?: ActionLink & { card?: Face }
  captioned?: boolean
  standalone?: string
  // Keep one board animation when an install, a rez and an ability all
  // changed the same card. Each log detail still belongs to its own line.
  parts?: BoardChange[]
  faces?: Face[]
  revealed?: readonly string[]
  counters?: CounterDelta[]
  counterFrom?: { uid: string; kind: 'power' | 'virus' }
  rootPower?: RootPower
  turnFrom?: Face
  strength?: StrengthChange
  subroutines?: SubroutineChange
  suppression?: 'off' | 'on'
  clickCost?: number
  clicks?: ClickMotion
  memory?: MemoryMotion
  handLimit?: HandLimitMotion
  purge?: VirusRemoval[]
  swept?: boolean
  advanceFrom?: Advancement['source']
}

function compact(compactMessage: Message) {
  return { compactMessage, compactLabel: english(compactMessage) }
}

function receipt(logMessage?: L.StructuredLog, fallback?: Message) {
  return logMessage ? { logMessage, label: logMessage.raw } : fallback && labeled(fallback)
}

const print = (id: string) => cardName(cards[id])
const compactName = (id: string) => cards[id].type === 'identity' ? cardAlias(originalIdentityName(canonicalSpelling(cards[id]))) : print(id)
const withSource = (message: Message, id?: string) => id ? join([message, print(id)]) : message
const countCards = (n: number) => msg(n === 1 ? '{0} card' : '{0} cards', n)
const clickAmount = (n: number) => named(Math.abs(n) === 1 ? '{n} click' : '{n} clicks', { n: signed(n) })

export function runMessage(result: RunOutcome, previous: View, current: View) {
  const site = current.servers.find(s => s.id === result.server) ?? previous.servers.find(s => s.id === result.server)
  const source = result.sourceId && cards[result.sourceId]
  const name = source && compactName(source.id)
  const summary = result.kind === 'success' ? msg('Run successful')
    : result.kind === 'jack' ? msg('Jacked out')
    : name ? msg('Stopped by {0}', name) : msg('Run ended')
  return site ? join([serverName(site.label), summary]) : summary
}

type Spot = {
  side: Side
  area: Pile | 'identity' | 'rig' | 'ice' | 'root'
  site?: Server
  face: Face
  host?: Face
  surface: string // UID of the outermost host visible on the mat
}
const title = (face: Face) => face.id && (canonicalSpelling(face) || canonicalSpelling(cards[face.id]))
const differs = <T>(a: T[] = [], b: T[] = []) => a.length !== b.length || a.some((x, i) => x !== b[i])

function locations(v: View) {
  const spots = new Map<string, Spot>()
  function put(spot: Spot) {
    spots.set(spot.face.uid, spot)
    for (const child of spot.face.hosted ?? []) {
      const side = hostedOwner(child, spot.face, spot.side)
      put({ ...spot, side, host: spot.face, face: child })
    }
  }
  function add(side: Side, area: Spot['area'], faces: Face[], site?: Server) {
    for (const face of faces) put({ side, area, face, site, surface: face.uid })
  }
  for (const side of sides) {
    const p = v[side]
    // Opponent hand slots are placeholders. Even revealed HQ handles expire
    // with the breach. Never treat those changes as card movements.
    if (v.side === side) add(side, 'hand', p.hand)
    add(side, 'score', p.scored)
    add(side, 'discard', p.discard)
    for (const face of p.other) put({ side, face, area: extraPile(face), surface: face.uid })
    add(side, 'identity', [p.identity])
  }
  add('runner', 'rig', v.rig)
  for (const site of v.servers) {
    add('corp', 'ice', site.ice, site)
    add('corp', 'root', site.root, site)
  }
  return spots
}

function slotName({ face, area, site, host }: Spot) {
  if (face.id) return titleMessage(face)
  const hidden = msg(area === 'ice' && !host ? 'Ice' : 'Facedown card')
  return site ? join([hidden, serverName(site.label)]) : hidden
}

// A rejoining player has the recorded facts before the previous board arrives.
export function recordedStats(view: View): BoardChange[] {
  if (!view.statChanges?.length) return []
  const spots = locations(view)
  return view.statChanges.map(change => {
    const spot = change.uid && spots.get(change.uid)
    return statFeedback(view, change, spot ? slotName(spot) : undefined)
  })
}

// Use this frame's projected host and slot. The card can change
// position or become visible to this viewer on a later decision.
function hostedOn(host: Face, { site, area }: Spot) {
  let slot: Message | undefined
  if (site && (area === 'ice' || area === 'root')) {
    const index = site[area].indexOf(host)
    if (index >= 0) slot = serverSlot(serverName(site.label), area, index + 1)
  }
  if (!title(host)) return msg('Hosted on {0}', slot ?? msg('facedown card'))
  const description = msg('Hosted on {0}', titleMessage(host))
  return slot ? join([description, slot]) : description
}

type CounterFact = CounterDelta & { at: number; event?: EventRef; covered: boolean }

function counterDeltas(before: Face | undefined, after: Face, facts?: CounterFact[], banks?: Map<string, number>) {
  if (!before?.counters && !after.counters && !facts?.length && !banks?.has(after.uid)) return []
  const amounts = new Map<string, number>()
  for (const { kind, amount } of facts ?? []) amounts.set(kind, (amounts.get(kind) ?? 0) + amount)
  // Credits use the resource ledger. Only old or missing decisions need
  // a balance comparison. A zero net receipt still owns its counter.
  if (banks) {
    if (banks.has(after.uid)) amounts.set('credit', banks.get(after.uid)!)
  } else for (const key of [...Object.keys(before?.counters ?? {}), ...Object.keys(after.counters ?? {})]) {
    const kind = key === 'hostedBadPub' ? 'badPub' : key
    const read = (f: Face) => kind === 'badPub' ? counterOn(f, kind) : f.counters?.[kind] ?? 0
    if (!amounts.has(kind)) amounts.set(kind, read(after) - (before ? read(before) : 0))
  }
  return [...amounts].flatMap(([kind, amount]) => amount ? [{ kind, amount }] : [])
}

function counterMessage({ kind, amount }: CounterDelta) {
  const n = signed(amount)
  switch (kind) {
    case 'credit': return msg('{0}₡ held', n)
    case 'badPub': return named(Math.abs(amount) === 1 ? '{n} bad publicity counter' : '{n} bad publicity counters', { n })
    case 'agenda': return named(Math.abs(amount) === 1 ? '{n} agenda counter' : '{n} agenda counters', { n })
    case 'power': return msg('{0} power', n)
    case 'advancement': return msg('{0} advancement', n)
    case 'virus': return msg('{0} virus', n)
    default: return msg('{0} {1}', n, msg(catalogKey(kind)))
  }
}

function cardChanges(previous: View, current: View, changes: BoardChange[], now: Map<string, Spot>,
    events: BoardEvent[], boosted: string | undefined, consecutive: boolean) {
  const facts = boardReceipts(previous, current)
  const arrivals = hostChanges(previous, current, events, consecutive)
  const complete = recordedMotion(current, consecutive)
  const stats = new Map<string, StatChange[]>()
  for (const change of current.statChanges ?? []) if (change.uid) {
    const list = stats.get(change.uid) ?? []
    list.push(change)
    stats.set(change.uid, list)
  }
  const old = locations(previous)
  const leavingEncounter = previous.run?.phase === 'encounter-ice' &&
    (current.run?.phase !== 'encounter-ice' || current.run.ice !== previous.run.ice)
  const purged = changes.some(c => c.purge?.length) ? changes.flatMap(c => c.purge ?? []) : undefined
  const placed = new Map<string, CounterFact[]>()
  const banks = complete ? new Map<string, number>() : undefined
  if (banks) for (const change of current.resources ?? []) {
    const uid = resourceBank(change)
    if (uid) banks.set(uid, (banks.get(uid) ?? 0) + change.amount)
  }
  function record(uid: string, fact: CounterFact) {
    const list = placed.get(uid) ?? []
    list.push(fact)
    placed.set(uid, list)
  }
  for (const r of facts ?? []) if (r.kind === 'counter') record(r.uid, {
    kind: r.counter, amount: r.amount, at: r.at, event: r.initial ? undefined : r.event,
    covered: !r.initial && r.counter !== 'advancement' &&
      !events.some(e => e.kind === 'run' && e.break?.source.uid === r.uid &&
        (r.event === undefined ? e.eventId === undefined && e.at === r.at : eventByRef(current, r.event) === e)),
  })
  for (const e of events) if (e.kind === 'purge') for (const victim of e.removed ?? [])
    record(victim.uid, { kind: 'virus', amount: -victim.amount, at: e.at, covered: false })
  // The placement links to its source in this seat's event stream.
  // Never pair a gain with a coincident debit or a matching card title.
  function counterOrigin(face: Face): BoardChange['counterFrom'] {
    const receipts = placed.get(face.uid)
    if (!face.id || face.facedown || receipts?.length !== 1) return
    const { kind, amount, at, event } = receipts[0]
    if (amount <= 0 || (kind !== 'power' && kind !== 'virus')) return
    const effect = eventByRef(current, event)
    if (effect?.at !== at || effect.kind !== 'effect' || effect.type !== 'board') return
    const cause = effect.cause
    if (cause?.kind !== 'card' || !cause.uid || cause.uid === face.uid) return
    const origin = now.get(cause.uid)
    if (origin?.face.id === cause.id && !origin.face.facedown) return { uid: cause.uid, kind }
  }
  function pulse({ side, area, surface, site, face }: Spot, label?: Message, moved = false, counters?: CounterDelta[]) {
    const card: BoardChange = { side, target: 'card', uid: surface, ...(label && labeled(label)) }
    if (surface !== face.uid) card.hosted = face.uid
    // Docking already shows the initial count on an attachment.
    if (counters?.length && !(moved && card.hosted)) {
      card.counters = counters.map(({ kind, amount }) => {
        const delta: CounterDelta = { kind: tokenKind(face, kind), amount }
        if (kind === 'credit' && face.stealthCredit) delta.stealthCredit = true
        return delta
      })
      const delta = counters.find(c => c.kind === 'advancement' && c.amount > 0)
      // The net change can span several effects or a missed decision.
      // Draw a link only when one placement accounts for the entire gain.
      const placed = consecutive && delta ? current.advancements?.filter(a => a.uid === face.uid) : undefined
      if (placed?.length === 1 && placed[0].amount === delta?.amount) {
        const source = placed[0].source
        if (source === 'pool' || (source && source.uid !== face.uid)) card.advanceFrom = source
      }
      const origin = consecutive && !moved && counterOrigin(face)
      if (origin) card.counterFrom = origin
    }
    changes.push(card)
    if (moved && site) changes.push({ side: 'corp', target: 'server', server: site.id })
    if (!card.hosted && area !== 'identity' && area !== 'rig' && area !== 'root' && area !== 'ice')
      changes.push({ side, target: area })
    return card
  }
  for (const [uid, spot] of old) if (!now.has(uid)) pulse(spot, undefined, true)
  for (const [uid, spot] of now) {
    const before = old.get(uid)
    const { face, area, site, host, side } = spot
    const moved = before?.area !== area || before.side !== side ||
      before.site?.id !== site?.id || before.host?.uid !== host?.uid
    if (moved && before) pulse(before, undefined, true)
    const a = before?.face
    const details: Message[] = []
    const owners: { message: Message; at?: number; covered: boolean; reason: string }[] = []
    const detail = (message: Message, reason: string, at?: number, covered = false) => {
      details.push(message)
      owners.push({ message, at, covered, reason })
    }
    const recorded = stats.get(uid)
    const motion = a && !moved && (recorded || !complete) ? cardMotion(a, face, complete ? recorded : undefined) : undefined
    // Keep the net change for animation. A recorded change supplies its
    // own values and placement, even if an earlier decision was missed.
    const stat = (kind: keyof typeof statReasons, message: Message) => {
      if (recorded?.some(c => c.stat === kind)) details.push(message)
      else detail(message, statReasons[kind])
    }
    const slot = (kind: 'rez' | 'derez' | 'move' | 'flip') =>
      facts?.findLast(r => r.kind === kind && r.uid === uid)?.at
    const install = moved && events.findLast(e => e.kind === 'install' && !e.offset && e.uid === uid)
    const swap = moved && events.findLast(e => e.kind === 'iceSwap' && (e.first === uid || e.second === uid))
    const movedAt = (install && install.at) || (swap && swap.at) || slot('move')
    let strength: StrengthChange | undefined
    if (moved && !host && site) {
      const destination = serverName(site.label)
      detail(before?.site ? join([msg('Moved to'), destination], ' ') : join([msg('Installed'), destination]),
        'relocation', movedAt, !!install && install.kind === 'install' && !install.id)
    }
    const arrival = arrivals.get(uid)
    if (host && arrival) detail(hostedOn(host, spot), 'hosting', arrival.at)
    const rez = slot('rez'), derez = slot('derez'), flip = slot('flip')
    const poweredUp = face.rezzed && (rez !== undefined || !complete && !a?.rezzed)
    const poweredDown = !face.rezzed && (derez !== undefined || !complete && a?.rezzed)
    if (poweredUp) detail(msg('Rezzed'), 'power state', rez, true)
    if (a && !moved) {
      if (poweredDown) detail(msg('Derezzed'), 'power state', derez, true)
      else if (flip !== undefined || !complete && (a.face ?? 0) !== (face.face ?? 0))
        detail(msg('Flipped'), 'face change', flip, true)
      else if (recorded?.some(c => c.stat === 'faceup'))
        stat('faceup', msg(!face.id || face.facedown ? 'Facedown' : 'Faceup'))
      else if (!complete && a.rezzed === face.rezzed && (a.id !== face.id || a.facedown !== face.facedown))
        detail(msg(!face.id || face.facedown ? 'Facedown' : 'Faceup'), 'visibility')
      if (motion?.strength) {
        stat('strength', statLabel('strength', motion.strength.from, motion.strength.to))
        // A breaker activation has its own step-by-step roll. Expiring
        // temporary modifiers as we pass the ice isn't another activation.
        if (!host && !leavingEncounter && uid !== boosted && a.id && a.id === face.id &&
            (area === 'ice' ? a.rezzed && face.rezzed : area === 'rig' && !a.facedown && !face.facedown))
          strength = motion.strength
      }
      if (site && motion?.advancement)
        stat('advancement', statLabel('advancement', motion.advancement.from, motion.advancement.to))
      if (motion?.types) stat('iceTypes', iceTypes(motion.types))
    }
    // Counters normally clear on leaving play. Don't describe that reset
    // as an activation or a payment by the former card.
    const counterFacts = placed.get(uid)
    const counters = counterDeltas(area === before?.area ? a : undefined, face, consecutive ? counterFacts : undefined, banks)
    // Keep individual receipts even when the last counter expires or
    // one is gained and spent before the next decision.
    for (const r of counterFacts ?? [])
      owners.push({ message: counterMessage(r), at: r.at, covered: r.covered, reason: 'counter' })
    for (const delta of counters) {
      if (delta.kind === 'credit' && current.resources) continue
      if (counterFacts?.some(r => r.kind === delta.kind)) details.push(counterMessage(delta))
      else detail(counterMessage(delta), 'counter')
    }
    // Movement can retain the last encounter until the Runner continues.
    const expiring = !!previous.run && (!current.run || (previous.run.ice === uid &&
      (current.run.ice !== uid || leavingEncounter)))
    const edit = a && area === 'ice' && !host && !moved && (motion?.subs || !complete)
      ? subroutineChange(a, face, expiring, motion?.subs)
      : undefined
    // Break and fire status is separate from changing the instruction list.
    const subsChanged = !!edit || (area === 'ice' && face.subs?.some((s, i) => {
      const t = a?.subs?.[i]
      return s.broken !== t?.broken || s.fired !== t?.fired
    }))
    if (edit) {
      if (motion?.subs) edit.source = statSource(motion.subs)
      stat('subroutines', edit.captionMessage)
      if (edit.repeatedMessage) stat('subroutines', edit.repeatedMessage)
    }
    const suppressionChanged = !host && motion?.suppression
    if (suppressionChanged) stat('suppression', statLabel('suppression', suppressionChanged.from, suppressionChanged.to))
    if (moved || details.length || subsChanged || counters.length || owners.length || recorded?.length) {
      const hidden = msg(area === 'ice' && !host ? 'Ice' : 'Facedown card')
      // Derezzing hides the new face, but the card that just powered down
      // was public. Don't transfer that name across a move or a later change.
      const known = title(face) ? face : !moved && a?.rezzed && !face.rezzed && title(a) ? a : undefined
      const name = known ? titleMessage(known) : site && !moved ? join([hidden, serverName(site.label)]) : hidden
      // Keep individual losses in history. The sweep replaces only the
      // virus animation, so a simultaneous derez or other change still flashes.
      const swept = purged?.some(p => p.uid === face.uid) && counters.some(d => d.kind === 'virus' && d.amount < 0)
      const remaining = swept ? counters.filter(d => d.kind !== 'virus') : counters
      const label = details.length ? join([name, ...details]) : undefined
      const card = pulse(spot, edit?.source && label ? join([edit.source, label], ' → ') : label, moved, remaining)
      if (owners.length) {
        const groups = new Map<number | string, typeof owners>()
        for (const item of owners) {
          const key = item.at ?? item.reason
          const group = groups.get(key) ?? []
          group.push(item)
          groups.set(key, group)
        }
        const assign = (row: BoardChange, group: typeof owners) => {
          const { at, reason } = group[0]
          if (at === undefined) row.standalone = reason
          else {
            row.logAt = at
            // The caption already names the incoming card. Repeat it
            // only if price sources intervene before its destination.
            if (reason === 'hosting' && install && face.id &&
                !facts?.some(r => r.kind === 'price' && r.at === at) &&
                cardMention(eventMessage(current, install)?.message, cards[face.id])) {
              row.inlineMessage = join(group.map(item => item.message))
            }
            if (group.every(item => item.covered)) row.captioned = true
          }
          return row
        }
        if (groups.size === 1 && !recorded?.length && !(counterFacts && (!consecutive || counterFacts.length > 1))) assign(card, owners)
        else card.parts = [...groups.values()].map(group => {
          const text = join([name, ...group.map(item => item.message)])
          const part = assign({ side, target: 'card', uid: spot.surface, ...labeled(text) }, group)
          if (group.some(item => item.reason === 'counter')) part.advanceFrom = card.advanceFrom
          return part
        })
      }
      if (recorded?.length)
        (card.parts ??= []).push(...recorded.map(change => statFeedback(current, change, slotName(spot))))
      if (suppressionChanged) card.suppression = suppressionChanged.to ? 'off' : 'on'
      if (edit) card.subroutines = edit
      if (strength) card.strength = strength
      // A reveal can show the same art without rezzing. Cards entering
      // play already rezzed have their own install motion.
      if (!moved && !host && area === 'root' && a && (poweredUp || poweredDown) && !!a.rezzed !== !!face.rezzed)
        card.rootPower = { from: a, viewer: current.side,
          rezzedId: rez !== undefined && poweredUp && !face.facedown ? face.id : undefined }
      // Only turn a physical copy in place. Installations, moves and
      // root/ice power changes already own the incoming print.
      if (a && !moved && (host || area === 'rig' || area === 'ice' || area === 'root' || area === 'resolving')) {
        const publicFlip = a.id && face.id && !a.facedown && !face.facedown &&
          !!a.rezzed === !!face.rezzed && (a.id !== face.id || (a.face ?? 0) !== (face.face ?? 0))
        const hostedRez = host && !a.rezzed && poweredUp && face.id
        if (publicFlip || hostedRez) card.turnFrom = a
      }
      if (swept && !remaining.length && details.length === 1 && !moved && !subsChanged) card.swept = true
      if (site && !face.id && details.length === 1 && counters[0]?.kind === 'advancement') {
        const amount = counters[0].amount
        const count = named(Math.abs(amount) === 1 ? '{n} counter' : '{n} counters', { n: signed(amount) })
        Object.assign(card, compact(join([serverName(site.label), count])))
      }
    }
  }
  for (const site of current.servers) {
    const a = previous.servers.find(s => s.id === site.id)
    // Identification is once per turn, even if the same central was
    // marked last turn and the intervening clear wasn't displayed.
    if (site.marked && (!a?.marked || previous.turn !== current.turn || previous.active !== current.active)) {
      const at = facts?.findLast(r => r.kind === 'mark' && r.server === site.id)?.at
      changes.push({ side: 'runner', target: 'mark', server: site.id, ...labeled(msg('Marked {0}', serverName(site.label))),
        ...(at ? { logAt: at, captioned: true } : { standalone: 'mark' }) })
    }
    // Compare only surviving ice; installing or removing inner ice shifts
    // indices without swapping the surviving pieces.
    const protects = (spot?: Spot) => spot?.site?.id === site.id && !spot.host && spot.area === 'ice'
    const was = a?.ice.filter(f => protects(now.get(f.uid))) ?? []
    const kept = site.ice.filter(f => protects(old.get(f.uid)))
    const swapped = kept.filter((f, i) => f.uid !== was[i]?.uid)
    if (swapped.length) {
      const swap = events.findLast(e => e.kind === 'iceSwap' && swapped.length === 2 &&
        swapped.every(f => f.uid === e.first || f.uid === e.second))
      changes.push({ side: 'corp', target: 'server', server: site.id, ...labeled(msg('Ice reordered · {0}', serverName(site.label))),
        ...(swap ? { logAt: swap.at, captioned: true } : { standalone: 'ice order' }) })
      for (const f of swapped) changes.push({ side: 'corp', target: 'card', uid: f.uid })
    }
  }
}

// Some effects both add and remove cards before either player can act. Use
// resolved events for these, even when the pile sizes end up unchanged.
function resolvedChanges(previous: View, current: View, changes: BoardChange[], now: Map<string, Spot>) {
  const toHand = { corp: 0, runner: 0 }
  const toDeck = { corp: 0, runner: 0 }
  const plays = new Map<string, BoardChange>()
  let boosted: string | undefined
  const events = boardEvents(previous, current)
  for (const event of groupBreaks(events)) {
    const first = changes.length
    const logMessage = eventMessage(current, event)
    const withSource = (message: Message, id?: string) =>
      id ? join([message, cardMention(logMessage?.message, cards[id]) ?? print(id)]) : message
    if (event.boosts) boosted = event.boosts[0].source
    const side = 'side' in event ? event.side : 'runner'
    const pulse = (target: Target, message?: Message) =>
      changes.push({ side, target, ...(message && labeled(message)) })
    const fromLog = (target: Target, fallback?: Message) =>
      changes.push({ side, target, ...receipt(logMessage, fallback) })
    const departure = event.kind === 'transfer' ? event.from :
      event.kind === 'install' || event.kind === 'play' || event.kind === 'trash' ? event.zone :
      event.kind === 'discard' ? 'hand' : undefined
    if (departure === 'hand' || departure === 'deck') pulse(departure)
    if (event.kind === 'sabotage') {
      if (event.hq) pulse('hand')
      if (event.rd) pulse('deck')
    }
    switch (event.kind) {
      case 'psi': {
        const comparison = event.corp === event.runner ? ' = ' : ' ≠ '
        const result = join([msg('Psi · Corp'), msg('{0}', event.corp)], ' ')
        const runner = join([msg('Runner'), msg('{0}', event.runner)], ' ')
        const summary = join([result, runner], comparison)
        changes.push({ side: 'corp', target: 'card', uid: event.uid, bidResult: true, psi: event,
          ...compact(summary), ...receipt(logMessage, join([print(event.id), summary])) })
        break
      }
      case 'trace': {
        const totals = msg('{0}–{1}', event.base + event.corp, event.link + event.runner)
        const summary = withSource(join([msg(event.success ? 'Trace hit' : 'Evaded'), totals], ' '), event.id)
        changes.push({ side: 'runner', target: 'card', uid: event.uid, bidResult: true,
          ...compact(summary), ...receipt(logMessage, summary) })
        break
      }
      case 'prevent': {
        const blocked = msg(event.intercept === 'encounter' ? 'Ability blocked' : 'Stop prevented')
        // A removal already puts the card's name on the next line.
        const removed = events.some(e => e.kind === 'remove' && e.uid === event.uid && e.id === event.id)
        const effect = event.effectMessage ?? msg('@legacy', event.effect)
        changes.push({ side: event.side, target: 'card', uid: event.uid, prevention: true,
          ...labeled(withSource(effect, event.id)),
          ...(event.intercept && compact(removed ? blocked : withSource(blocked, event.id))) })
        break
      }
      case 'damage': {
        const hit = withSource(L.damage(event.amount, event.type), event.source)
        const formula = damageCalculationMessage(event)
        pulse('hand', formula ? join([hit, formula]) : hit)
        break
      }
      case 'return': {
        const { side, destination, id, source } = event
        if (destination === 'hand') toHand[side]++
        else toDeck[side]++
        const ice = !id && previous.servers.some(s => s.ice.some(f => f.uid === event.uid))
        const name = id ? print(id) : msg(ice ? 'Unrezzed ice' : 'Facedown card')
        const path = join([name, msg(pileName(side, destination))], ' → ')
        const summary = withSource(path, source !== id ? source : undefined)
        changes.push({ side, target: destination, ...receipt(logMessage, summary), ...compact(summary) })
        break
      }
      case 'transfer':
      case 'recover': {
        const { side, source } = event
        const { from, destination } = event.kind === 'recover' ? { from: 'discard', destination: 'hand' } as const : event
        if (destination === 'hand') toHand[side]++
        if (destination === 'deck') toDeck[side]++
        // End-turn discards already have a batch caption.
        if (destination === 'discard') break
        const path = join([msg(pileName(side, from)), msg(pileName(side, destination))], ' → ')
        const cause = source ? cards[source] : undefined
        const name = cause && compactName(cause.id)
        changes.push({ side, target: destination,
          ...labeled(cause ? join([cardName(cause), path]) : path),
          ...compact(name ? join([path, name]) : path) })
        break
      }
      case 'draw':
        toHand[event.side] += event.count
        changes.push({
          side: event.side, target: 'hand', drawAt: event.at, faces: drawnCards(event, current),
          ...labeled(withSource(join([msg('Draws'), countCards(event.count)], ' '), event.source)),
        })
        pulse('deck')
        break
      case 'mulligan':
        pulse('hand', msg('Takes a mulligan'))
        pulse('deck')
        break
      case 'score':
      case 'addToScore':
      case 'steal': {
        const card = print(event.id)
        const message = event.kind === 'addToScore' ? msg('Adds {0} to score area', card)
          : join([msg(event.kind === 'score' ? 'Scores' : 'Steals'), card], ' ')
        changes.push({ side: event.side, target: 'score', ...labeled(message), award: event })
        break
      }
      case 'forfeit': {
        const label = msg('Forfeits {0}', print(event.id))
        const points = event.points === undefined ? label : join([label, agendaPointMessage(event.points)])
        changes.push({ side: event.side, target: 'score', ...labeled(points), destination: 'removed' })
        break
      }
      case 'play': {
        const play: BoardChange = { side: event.side, target: 'resolving', ...labeled(msg('Plays {0}', print(event.id))), played: event.id }
        if (event.uid) plays.set(event.uid, play)
        changes.push(play)
        break
      }
      case 'resolve': {
        const { side, id, uid, destination } = event
        // A copy can be returned to hand and played again. Verify the
        // exact invocation before combining its play with its destination.
        const play = plays.get(uid)
        const origin = event.cause?.kind === 'card' ? event.cause.playEvent : undefined
        if (play && (origin !== undefined ? play.playedEvent === origin :
            event.eventId === undefined || play.playedEvent === event.ownerEvent)) {
          play.destination = destination
          play.target = destination
          plays.delete(uid)
        } else {
          changes.push({ side, target: destination, uid, ...labeled(print(id)), destination })
        }
        break
      }
      case 'install':
        // Corp and hosted installs have a destination and a seat-visible
        // caption in cardChanges. Don't repeat them as a play.
        if (event.side === 'runner' && event.id && !(event.uid && now.get(event.uid)?.host))
          changes.push({ side: event.side, target: 'other', ...labeled(msg('Installs {0}', print(event.id))), played: event.id })
        break
      case 'discard': pulse('discard', msg('Discards {0}', event.count)); break
      case 'sabotage': {
        const { side, hq, rd, ids } = event
        const split = join([...(hq ? [msg('{0} {1}', hq, msg('HQ'))] : []),
          ...(rd ? [msg('{0} {1}', rd, msg('R&D'))] : [])], ', ')
        const summary = named('Sabotage {n}', { n: split })
        changes.push({ side, target: 'discard', ...receipt(logMessage, summary), ...compact(summary),
          faces: ids?.map((id, i) => ({ id, uid: 'sabotage-' + i })) })
        if (rdFacedown(event, current.side)) changes.at(-1)!.archiveFacedown = true
        break
      }
      case 'trash': {
        const trash = event.id ? L.trashed(print(event.id)) : logMessage?.message
        const destination = trashDestination(event)
        if (destination === 'removed') pulse('removed', trash ? join([trash, msg('Removed from game')]) : msg('Removed from game'))
        else if (event.id) pulse(destination, trash)
        else fromLog(destination)
        const facedown = rdFacedown(event, current.side)
        if (facedown !== undefined) changes.at(-1)!.archiveFacedown = facedown
        const owner = trashOwner(current, event)
        if (owner && event.role && destination === 'discard')
          changes.at(-1)!.movement = { owner, role: event.role,
            card: event.id && event.uid ? { id: event.id, uid: event.uid } : undefined }
        break
      }
      case 'shuffle': {
        // A search can also reveal, install or add a card to hand. Keep
        // the cut on the deck without burying that outcome in the feed.
        if (event.offset) {
          pulse('deck')
          break
        }
        const { side, count, source } = event
        const deck = msg(pileName(side, 'deck'))
        const summary = withSource(count ? msg('Shuffled {0} into {1}', count, deck) : join([msg('Shuffled'), deck], ' '), source)
        toDeck[side] += count ?? 0
        changes.push({ side, target: 'deck', ...receipt(logMessage, summary), ...compact(summary) })
        break
      }
      case 'purge':
        changes.push({ side: event.side, target: 'purge', ...receipt(logMessage), purge: event.removed })
        break
      case 'remove':
        if (event.id) changes.push({
          side: event.side, target: 'removed', ...labeled(print(event.id)), destination: 'removed',
        })
        else fromLog('removed', msg('Card removed from game'))
        break
      case 'aside': fromLog('aside'); break
      case 'reveal': {
        const { ids, side, source } = event
        if (!ids?.length) {
          // Private looks and older replays have a log line only.
          fromLog('other')
          break
        }
        const label = withSource(msg('Revealed {0}', countCards(ids.length)), source)
        changes.push({ side, target: 'other', ...labeled(label), revealed: ids,
          ...compact(ids.length === 1 ? msg('Revealed · {0}', print(ids[0])) : label) })
        break
      }
      case 'successfulRun':
      case 'run':
        // A standalone boost already appears in the live card deltas.
        if (event.kind === 'run' && event.boost) break
        if (event.outcome) changes.push({
          side: 'runner', target: 'run', ...labeled(runMessage(event.outcome, previous, current)), outcome: event.outcome,
        })
        else if (event.kind === 'run' && event.replacement) {
          const { target, source } = event.replacement
          const site = current.servers.find(s => s.id === target)
          const summary = site ? msg('Breach {0} instead', serverName(site.label)) : join([print(source.id), msg('No breach')])
          changes.push({ side: 'runner', target: 'run', ...compact(summary), ...receipt(logMessage, summary) })
        } else if (event.kind === 'run' && event.blockedSteal) {
          changes.push({ side: 'runner', target: 'run', blockedSteal: event.blockedSteal,
            ...receipt(logMessage, msg('Can’t steal {0}', print(event.blockedSteal))) })
        } else if (event.kind === 'run' && event.break) {
          const { boosts, break: hit } = event
          const broken = breakMessage(hit)
          const strength = boosts && msg('Strength {0}', msg('{0} → {1}', boosts[0].from, boosts.at(-1)!.to))
          changes.push({ side: event.side, target: 'run', ...labeled(strength ? join([broken, strength]) : broken), break: hit })
        } else if (event.kind === 'run' && event.bypass)
          changes.push({ side: event.side, target: 'run', ...receipt(logMessage), bypass: true })
        else fromLog('run')
        break
    }
    // Silent movements share the previous ordinal but have no caption of
    // their own. Only link details to a line this event actually emitted.
    for (let i = first; i < changes.length; i++) {
      const change = changes[i]
      if (!change.label) continue
      if (change.played) change.playedEvent = eventRef(current, event)
      if (!event.offset) change.logAt = event.at
      else if (!change.logAt) {
        change.logAt = movementOwner(current, event, previous.logCount ?? 0)
        if (!change.logAt) change.standalone = 'silent ' + event.kind
      }
    }
  }
  return { toHand, toDeck, boosted, events }
}

function handLimitFeedback(current: View, side: Side, handLimit: HandLimitMotion, events: BoardEvent[], steps: NumericStat[]): BoardChange {
  const causes = steps.flatMap(({ cause, from, to }) => {
    const event = cause.kind === 'event' ? eventByRef(current, cause.event) :
      cause.kind === 'entry' ? events.find(e => !e.offset && e.at === cause.at) : undefined
    const core = event?.kind === 'damage' && event.type === 'core'
    const card = cause.kind === 'card' ? cause : core && event.source ? { id: event.source, uid: event.sourceUid }
      : event && 'id' in event && event.id ? { id: event.id, uid: 'uid' in event ? event.uid : undefined } : undefined
    if (card && steps.length === 1) handLimit.source = { id: card.id, uid: card.uid }
    if (core && steps.length === 1) handLimit.damageEvent = eventRef(current, event) ?? event.at
    const name = core ? msg('Core damage') : card ? compactName(card.id) : undefined
    return name ? [steps.length === 1 ? name : msg('{0} {1}', name, signed(to - from))] : []
  })
  const { from, to } = handLimit
  return { side, target: 'hand', handLimit,
    ...labeled(join([statLabel('handSize', from, to), ...causes])),
    ...compact(join([msg('{0} {1}', msg('Limit'), to), ...causes])) }
}

function clickFeedback(previous: View, current: View, side: Side, nextTurn: boolean, consecutive: boolean): BoardChange | undefined {
  const from = previous[side].clicks, to = current[side].clicks
  const steps = current.clickChanges?.filter(c => c.side === side)
  // The refresh belongs to Shift. Start-of-turn effects such as Otto
  // Campaign begin at the refreshed balance, including any modifiers.
  if (nextTurn && current.active !== side) return
  if (consecutive && steps?.length) {
    const start = nextTurn ? steps[0].before : from
    let count = start
    const complete = steps.every(change => {
      if (count !== change.before || !change.amount) return false
      count += change.amount
      return count >= 0
    })
    // A skipped decision can have the right net delta by coincidence.
    // Show a card route only for a continuous history of this balance.
    if (complete && count === to) {
      if (steps.length === 1 && !steps[0].source) {
        const { amount } = steps[0]
        const routine = amount === -1 && previous.phase === 'action' && previous.active === side
        return { side, target: 'clicks', clicks: { from: start, to: count }, ...(!routine && labeled(clickAmount(amount))) }
      }
      const label = join(steps.map(c => withSource(clickAmount(c.amount), c.source?.id)), ' → ')
      const short = msg('{0} clicks', opaque(steps.map(c => signed(c.amount)).join(' → ')))
      return { side, target: 'clicks', clicks: { from: start, to, effects: steps }, ...labeled(label), ...compact(short) }
    }
  }
  if (nextTurn) {
    const usual = side === 'runner' ? 4 : 3
    return { side, target: 'clicks', ...(to !== usual && labeled(msg(to === 1 ? '{0} click left' : '{0} clicks left', to))) }
  }
  if (from === to) return
  const delta = to - from
  const routine = delta === -1 && previous.phase === 'action' && previous.active === side
  return { side, target: 'clicks', clicks: { from, to },
    ...(!routine && labeled(clickAmount(delta))) }
}

export function boardChanges(previous: View, current: View, consecutive = true): BoardChange[] {
  if (previous === current || previous.side !== current.side || eventRewind(previous, current)) return []
  const changes: BoardChange[] = []
  const now = locations(current)
  const { toHand, toDeck, boosted, events } = resolvedChanges(previous, current, changes, now)
  cardChanges(previous, current, changes, now, events, boosted, consecutive)
  const complete = recordedMotion(current, consecutive)
  const nextTurn = previous.turn !== current.turn || previous.active !== current.active
  for (const side of sides) {
    const before = previous[side]
    const after = current[side]
    const pulse = (target: Target, message?: Message) => changes.push({
      side, target, ...(message && { ...labeled(message), standalone: target + ' balance' }),
    })
    const clicks = clickFeedback(previous, current, side, nextTurn, consecutive)
    const facts = boardReceipts(previous, current)?.flatMap(r => (r.kind === 'clicks' || r.kind === 'clickCost') &&
      r.side === side ? [r] : []) ?? []
    for (const event of events) if ((event.kind === 'play' || event.kind === 'purge') && event.side === side && event.clickCost)
      facts.push({ kind: 'clickCost', side, at: event.at, event: eventRef(current, event), amount: -event.clickCost })
    // The mat shows the balance. Each action owns its price even when a
    // refund cancels it out or a choice delayed the public caption.
    if (clicks) changes.push(clicks)
    if (nextTurn && clicks?.label && !clicks.clicks) {
      const lines = current.logMessages ?? []
      const turn = lines.findLastIndex(l => l.turn === current.turn && l.side === side)
      const at = (current.logCount ?? 0) - lines.length + turn + 1
      if (turn >= 0 && previous.logCount !== undefined && at > previous.logCount) clicks.logAt = at
      else clicks.standalone = 'click refresh'
    }
    if (facts.length) {
      const parts: BoardChange[] = facts.sort((a, b) => {
        const left = eventPosition(current, a.event), right = eventPosition(current, b.event)
        return left !== undefined && right !== undefined ? left - right : a.at - b.at
      }).map(f => {
        const amount = clickAmount(f.amount)
        return { side, target: 'clicks', ...(clicks?.label && labeled(amount)), logAt: f.at,
          captioned: true, ...(f.kind === 'clickCost' && { clickCost: -f.amount }) }
      })
      if (clicks?.clicks) clicks.parts = parts
      else changes.push(...parts)
    } else if (clicks?.clicks && clicks.label) {
      // A paid action can pause before announcing its price. Keep the
      // immediate balance on the mat without adding a second log charge.
      if (current.receipts && current.phase === 'choice' && clicks.clicks.to < clicks.clicks.from)
        clicks.captioned = true
      else clicks.standalone = 'click balance'
    }
    // Card searches and older recordings can change counts without a receipt.
    // Report the net changes without guessing the card or its origin.
    const hand = after.hand.length - before.hand.length
    const deck = after.deck - before.deck
    if (hand) pulse('hand', !current.statChanges && hand > toHand[side] ? msg('{0} {1}', msg(side === 'corp' ? 'HQ' : 'Grip'), signed(hand)) : undefined)
    if (deck) pulse('deck', !current.statChanges && deck > toDeck[side] ? msg('{0} {1}', msg(side === 'corp' ? 'R&D' : 'Stack'), signed(deck)) : undefined)
    const stats = current.statChanges?.filter(c => !c.uid && c.side === side) ?? []
    const motion = complete ? stats : undefined
    const steps = (stat: NumericStat['stat']) => stats.filter((c): c is NumericStat => c.stat === stat)
    const playerStat = (stat: 'handSize' | 'maxMemory' | 'points' | 'goal', motion?: BoardChange) => {
      const parts = steps(stat).map(c => statFeedback(current, c))
      if (motion) {
        if (parts.length) motion.parts = parts
        else if (motion.label) motion.standalone = statReasons[stat]
        changes.push(motion)
      } else changes.push(...parts)
    }
    const limits = statRange('handSize', motion, before.handSize, after.handSize)
    playerStat('handSize', limits && handLimitFeedback(current, side, limits, events, complete ? steps('handSize') : []))
    let points = after.points - before.points
    const scores = changes.filter((c): c is BoardChange & { label: string } =>
      c.side === side && c.target === 'score' && !!c.label)
    // A card's value on entry can differ from the net change after
    // triggers. Keep each recorded award distinct from later points.
    for (const score of scores) {
      const value = score.award?.points
      if (value === undefined) continue
      appendLabel(score, agendaPointMessage(value))
      points -= value
    }
    for (const e of events) if (e.kind === 'forfeit' && e.side === side) points -= e.points ?? 0
    playerStat('points', !complete && points ? { side, target: 'score', ...labeled(agendaPointMessage(points)) } : undefined)
    playerStat('goal', complete || before.goal === after.goal ? undefined :
      { side, target: 'score', ...labeled(statLabel('goal', before.goal, after.goal)) })
    const memoryRange = statRange('maxMemory', motion, before.maxMemory, after.maxMemory)
    if (side === 'runner' && (before.memory !== after.memory || memoryRange)) {
      const from = before.memory ?? 0, to = after.memory ?? 0
      const limit = memoryRange?.to ?? after.maxMemory ?? 0
      const oldLimit = memoryRange?.from ?? limit
      // Losing a console can fill the last unit, or put the rig over its
      // limit and force a trash. Only the first case just ran out of room.
      const filled = from < oldLimit && to === limit && limit > 0
      const memory: BoardChange = { side, target: 'memory', memory: { from, to, oldLimit, limit, filled } }
      if (oldLimit !== limit) Object.assign(memory, labeled(statLabel('maxMemory', oldLimit, limit)))
      playerStat('maxMemory', memory)
    } else if (side === 'runner') playerStat('maxMemory')
  }
  if (nextTurn) changes.push({ side: current.active, target: 'turn' })
  const a = previous.run, b = current.run
  if (a?.phase !== b?.phase || a?.position !== b?.position || a?.ice !== b?.ice || a?.server !== b?.server) {
    changes.push({ side: 'runner', target: 'run' })
    if (b) changes.push({ side: 'corp', target: 'server', server: b.server })
    if (b?.ice) changes.push({ side: 'corp', target: 'card', uid: b.ice })
  }
  const mission = current.statChanges?.find(s => s.stat === 'mission')
  if (mission) changes.push({ ...statFeedback(current, mission), side: current.side })
  else if (!complete && (differs(previous.mission?.progress, current.mission?.progress) ||
      differs(previous.mission?.targets, current.mission?.targets)))
    changes.push({ side: current.side, target: 'mission', ...labeled(msg('Objective updated')), standalone: 'mission' })
  return changes
}
