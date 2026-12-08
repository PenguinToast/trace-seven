import { appendLabel, cardName, english, joinMessages as join, labeled, mentionsCard, msg, named, serverName, type Message } from '../../engine/messages.ts'
import * as L from '../../engine/logMessages.ts'
import { agendaPointMessage, type Award } from './agendaFeedback.ts'
import { damageCalculationMessage } from './damageCalculation.ts'
import { drawnCards } from './drawFeedback.ts'
import { breakMessage, groupBreaks } from './breakFeedback.ts'
import { cards } from '../../catalog.ts'
import { boardEvents, eventMessage, newLogMessages } from '../../logEvents.ts'
import { sides } from '../../protocol.ts'
import type { Advancement, BoardEvent, ClickChange, DamageHit, Face, RunOutcome, Server, Side, SubroutineBreak, View, VirusRemoval } from '../../types.ts'
import { cardStats } from '../cards/cardStats.ts'
import { identityName } from '../cards/names.ts'
import { extraPile, type extraPiles, pileName } from './piles.ts'
import { subroutineChange, type SubroutineChange } from './subroutineChanges.ts'

type Pile = 'hand' | 'score' | 'discard' | keyof typeof extraPiles
type Target = Pile | 'card' | 'server' | 'mark' | 'deck' | 'clicks' | 'memory' | 'purge' | 'turn' | 'run' | 'mission'
export type CounterDelta = { kind: string; amount: number }
export type RootPower = { from: Face; viewer: Side }
export type StrengthChange = { from: number; to: number }
export type ClickMotion = { from: number; to: number; effects?: ClickChange[] }
export type MemoryMotion = { from: number; to: number; oldLimit: number; limit: number; filled: boolean }
export type HandLimitMotion = { from: number; to: number; source?: { id: string; uid?: string } }
export type BoardChange = {
  labelMessage?: Message
  compactMessage?: Message
  logMessage?: L.StructuredLog
  side: Side
  target: Target
  uid?: string
  hosted?: boolean
  server?: string
  label?: string
  compactLabel?: string
  played?: string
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
  captioned?: boolean
  standalone?: string
  // Keep one board animation when an install, a rez and an ability all
  // changed the same card. Each log detail still belongs to its own line.
  parts?: BoardChange[]
  faces?: Face[]
  revealed?: readonly string[]
  counters?: CounterDelta[]
  rootPower?: RootPower
  strength?: StrengthChange
  subroutines?: SubroutineChange
  suppression?: 'off' | 'on'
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

const print = (id: string) => cardName(cards[id].title)
const withSource = (message: Message, id?: string) => id ? join([message, print(id)]) : message
const countCards = (n: number) => msg(n === 1 ? '{0} card' : '{0} cards', n)
const clickAmount = (n: number) => named(Math.abs(n) === 1 ? '{n} click' : '{n} clicks', { n: signed(n) })

export function runMessage(result: RunOutcome, previous: View, current: View) {
  const site = current.servers.find(s => s.id === result.server) ?? previous.servers.find(s => s.id === result.server)
  const source = result.sourceId && cards[result.sourceId]
  const name = source && (source.type === 'identity' ? identityName(source.title) : source.title)
  const summary = result.kind === 'success' ? msg('Run successful')
    : result.kind === 'jack' ? msg('Jacked out')
    : name ? msg('Stopped by {0}', cardName(name)) : msg('Run ended')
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
const title = (face: Face) => face.id && (face.title || cards[face.id]?.title)
const signed = (n: number) => (n > 0 ? '+' : '−') + Math.abs(n)
const differs = <T>(a: T[] = [], b: T[] = []) => a.length !== b.length || a.some((x, i) => x !== b[i])

function locations(v: View) {
  const spots = new Map<string, Spot>()
  function put(spot: Spot) {
    spots.set(spot.face.uid, spot)
    for (const child of spot.face.hosted ?? []) {
      const side = child.id ? cards[child.id].side : spot.side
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

function counterDeltas(before: Face | undefined, after: Face) {
  if (!before?.counters && !after.counters) return []
  const counts = (f?: Face) => {
    const values = new Map<string, number>()
    if (!f?.counters) return values
    for (const { kind, count } of cardStats(f))
      if (count !== undefined) values.set(kind, count)
    return values
  }
  const old = counts(before)
  const now = counts(after)
  const changes: CounterDelta[] = []
  for (const kind of new Set([...old.keys(), ...now.keys()])) {
    const amount = (now.get(kind) ?? 0) - (old.get(kind) ?? 0)
    if (amount) changes.push({ kind, amount })
  }
  return changes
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
    default: return msg('{0} {1}', n, msg(kind))
  }
}

// Earlier recordings only have prose for these actions.
function counterAction(message: Message, name: string, unit: Message) {
  if (message.key !== '@join') return
  const action = message.args?.[0], source = message.args?.[1]
  if (typeof action !== 'object' || typeof source !== 'object' || source.key !== '@card' || source.args?.[0] !== name) return
  const value = action.args?.counter
  if (typeof value === 'object' && value.key === unit.key && value.args?.n === unit.args?.n) return action
}

function cardChanges(previous: View, current: View, changes: BoardChange[], now: Map<string, Spot>,
    events: BoardEvent[], lines: L.StructuredLog[], boosted?: string) {
  function unique(match: (line: L.StructuredLog) => boolean) {
    const i = lines.findIndex(match)
    if (i >= 0 && i === lines.findLastIndex(match) && current.logCount !== undefined)
      return current.logCount - lines.length + i + 1
  }
  // A caption naming one printing can match two different copies. If
  // both changed by that amount, neither slot can safely claim the line.
  const counterClaims = new Map<number, BoardChange>()
  function claim(card: BoardChange, at: number | undefined, captioned = false) {
    if (at === undefined) return
    const other = counterClaims.get(at)
    if (other) {
      delete other.logAt
      delete other.captioned
      return
    }
    counterClaims.set(at, card)
    card.logAt = at
    if (captioned) card.captioned = true
  }
  const facts = current.boardReceipts?.filter(r => r.at > (previous.logCount ?? 0))
  const old = locations(previous)
  const leavingEncounter = previous.run?.phase === 'encounter-ice' &&
    (current.run?.phase !== 'encounter-ice' || current.run.ice !== previous.run.ice)
  const purged = changes.some(c => c.purge?.length) ? changes.flatMap(c => c.purge ?? []) : undefined
  const sockets = new Map<string, BoardChange>()
  function pulse({ side, area, surface, site, face }: Spot, label?: Message, moved = false, counters?: CounterDelta[]) {
    const card: BoardChange = { side, target: 'card', uid: surface, ...(label && labeled(label)) }
    if (surface !== face.uid) {
      card.hosted = true
      // One tab per host. Docking shows the initial count. For subsequent
      // changes, combine like deltas, never net a spend against a gain.
      // Mixed changes keep their individual receipts and a plain pulse.
      if (!moved && counters?.length) {
        const tab = sockets.get(surface)
        if (!tab) {
          sockets.set(surface, card)
          if (counters.length === 1) card.counters = counters
        } else {
          const first = tab.counters?.[0], next = counters[0]
          if (first && counters.length === 1 && first.kind === next.kind && first.amount * next.amount > 0)
            first.amount += next.amount
          else delete tab.counters
        }
      }
    } else if (counters?.length) {
      card.counters = counters
      const delta = counters.find(c => c.kind === 'advancement' && c.amount > 0)
      // The net change can span several effects or a missed decision.
      // Draw a link only when one placement accounts for the entire gain.
      const placed = delta && current.advancements?.filter(a => a.uid === surface)
      if (placed?.length === 1 && placed[0].amount === delta?.amount) {
        const source = placed[0].source
        if (source === 'pool' || (source && source.uid !== surface)) card.advanceFrom = source
      }
    }
    changes.push(card)
    if (moved && site) changes.push({ side: 'corp', target: 'server', server: site.id })
    if (area !== 'identity' && area !== 'rig' && area !== 'root' && area !== 'ice')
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
    const slot = (kind: 'rez' | 'derez' | 'move' | 'boost' | 'flip') =>
      facts?.findLast(r => r.kind === kind && r.uid === uid)?.at
    const install = moved && events.findLast(e => e.kind === 'install' && !e.offset && e.uid === uid)
    const swap = moved && events.findLast(e => e.kind === 'iceSwap' && (e.first === uid || e.second === uid))
    const movedAt = (install && install.at) || (swap && swap.at) || slot('move')
    const entered = moved && events.findLast(e => (e.kind === 'score' || e.kind === 'steal' || e.kind === 'addToScore' || e.kind === 'play') && e.uid === uid)
    const initial = (entered && entered.at) || slot('rez') || movedAt
    let strength: StrengthChange | undefined
    if (moved && !host && site) {
      const destination = serverName(site.label)
      detail(before?.site ? join([msg('Moved to'), destination], ' ') : join([msg('Installed'), destination]),
        'relocation', movedAt, !!install && install.kind === 'install' && !install.id)
    }
    if (host && host.uid !== before?.host?.uid) {
      const name = title(host)
      detail(msg('Hosted on {0}', name ? cardName(name) : msg('facedown card')), 'hosting', movedAt)
    }
    if (face.rezzed && !a?.rezzed) detail(msg('Rezzed'), 'power state', slot('rez'), true)
    if (a && !moved) {
      if (a.rezzed && !face.rezzed) detail(msg('Derezzed'), 'power state', slot('derez'), true)
      else if ((a.face ?? 0) !== (face.face ?? 0)) detail(msg('Flipped'), 'face change', slot('flip'), true)
      else if (a.rezzed === face.rezzed && (a.id !== face.id || a.facedown !== face.facedown))
        detail(msg(!face.id || face.facedown ? 'Facedown' : 'Faceup'), 'visibility', slot('flip'))
      if (a.strength !== undefined && face.strength !== undefined && a.strength !== face.strength) {
        const finish = leavingEncounter && face.strength < a.strength
          ? changes.findLast(c => c.break?.full && c.break.source.uid === uid) : undefined
        const boost = face.strength > a.strength ? slot('boost') : undefined
        const counter = facts?.filter(r => r.kind === 'counter' && r.uid === uid)
        const owner = boost ?? finish?.logAt ?? (counter?.length === 1 ? counter[0].at : undefined)
        detail(msg('{0} strength', signed(face.strength - a.strength)), 'strength modifier', owner)
        // A breaker activation has its own step-by-step roll. Expiring
        // temporary modifiers as we pass the ice isn't another activation.
        if (!host && !leavingEncounter && uid !== boosted && a.id && a.id === face.id &&
            (area === 'ice' ? a.rezzed && face.rezzed : area === 'rig' && !a.facedown && !face.facedown))
          strength = { from: a.strength, to: face.strength }
      }
      if (site && a.advancement !== undefined && face.advancement !== undefined && a.advancement !== face.advancement)
        detail(msg('Needs {0} advancements', face.advancement), 'advancement requirement')
      if (face.iceTypes && a.iceTypes && differs(a.iceTypes, face.iceTypes))
        detail(face.iceTypes.length ? join(face.iceTypes.map(type => msg(type)), ' / ') : msg('Ice types removed'), 'ice types')
    }
    // Counters normally clear on leaving play. Don't describe that reset
    // as an activation or a payment by the former card.
    const counters = counterDeltas(area === before?.area ? a : undefined, face)
    for (const delta of counters) {
      if (delta.kind === 'credit' && current.resources) continue
      // Net counter motion is useful on the board. The transcript keeps
      // separate changes even on two identical copies or repeated use of one.
      const receipts = facts?.flatMap(r => r.kind === 'counter' && r.uid === uid && r.counter === delta.kind ? [r] : [])
      if (receipts?.length && receipts.reduce((n, r) => n + r.amount, 0) === delta.amount) {
        details.push(counterMessage(delta))
        for (const r of receipts) owners.push({
          message: counterMessage({ kind: r.counter, amount: r.amount }), at: r.at,
          covered: r.counter !== 'advancement' &&
            !events.some(e => e.kind === 'run' && e.break?.source.uid === uid && e.at === r.at),
          reason: 'counter',
        })
      } else {
        const purge = delta.kind === 'virus' && events.find(e => e.kind === 'purge' &&
          e.removed?.some(c => c.uid === uid && c.amount === -delta.amount))
        detail(counterMessage(delta), 'counter', (purge && purge.at) || (delta.amount > 0 ? initial : undefined))
      }
    }
    const subsChanged = a?.subs?.length !== face.subs?.length || face.subs?.some((s, i) => {
      const t = a?.subs?.[i]
      return s.label !== t?.label || s.broken !== t.broken || s.fired !== t.fired
    })
    // Movement can retain the last encounter until the Runner continues.
    const expiring = !!previous.run && (!current.run || (previous.run.ice === uid &&
      (current.run.ice !== uid || leavingEncounter)))
    const edit = subsChanged && a && area === 'ice' && !host && !moved
      ? subroutineChange(a, face, expiring)
      : undefined
    if (edit) {
      const source = a?.hosted?.find(f => f.suppressesHost) ?? face.hosted?.find(f => f.suppressesHost)
      const suppression = source && events.find(e => (e.kind === 'install' || e.kind === 'trash') && e.uid === source.uid)
      const removed = facts?.filter(r => r.kind === 'counter' && r.uid === uid && r.amount === -edit.removed.length)
      const at = suppression?.at ?? (removed?.length === 1 ? removed[0].at : undefined)
      detail(edit.captionMessage, 'subroutine changes', at)
      if (edit.repeatedMessage) detail(edit.repeatedMessage, 'subroutine changes', at)
    }
    const suppressionChanged = !moved && !host && !!a?.suppressed !== !!face.suppressed
    if (moved || details.length || subsChanged || counters.length || suppressionChanged) {
      const hidden = msg(area === 'ice' && !host ? 'Ice' : 'Facedown card')
      // Derezzing hides the new face, but the card that just powered down
      // was public. Don't transfer that name across a move or a later change.
      const known = title(face) || (!moved && a?.rezzed && !face.rezzed && title(a))
      const name = known ? cardName(known) : site && !moved ? join([hidden, serverName(site.label)]) : hidden
      // Keep individual losses in history. The sweep replaces only the
      // virus animation, so a simultaneous derez or other change still flashes.
      const swept = purged?.some(p => p.uid === face.uid) && counters.some(d => d.kind === 'virus' && d.amount < 0)
      const remaining = swept ? counters.filter(d => d.kind !== 'virus') : counters
      const label = details.length ? join([name, ...details]) : undefined
      const card = pulse(spot, edit?.source && label ? join([cardName(edit.source), label], ' → ') : label, moved, remaining)
      if (current.receipts && owners.length) {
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
            if (group.every(item => item.covered)) row.captioned = true
          }
          return row
        }
        if (groups.size === 1) assign(card, owners)
        else card.parts = [...groups.values()].map(group => {
          const text = join([name, ...group.map(item => item.message)])
          const part = assign({ side, target: 'card', uid: spot.surface, ...labeled(text) }, group)
          if (group.some(item => item.reason === 'counter')) part.advanceFrom = card.advanceFrom
          return part
        })
      } else if (!current.receipts && moved) {
        const install = events.find(e => e.kind === 'install' && !e.offset && e.uid === uid)
        if (install) {
          card.logAt = install.at
          if (!known && !host && details.length === 1) card.captioned = true
        }
      } else if (!current.receipts && known && !!a?.rezzed !== !!face.rezzed) {
        const key = face.rezzed ? 'Corp rezzes {card} for {credits}' : 'Corp derezzes {card}'
        card.logAt = unique(line => {
          const head = line.message.key === '@join' ? line.message.args?.[0] : line.message
          return typeof head === 'object' && head.key === key && mentionsCard(head, known)
        })
        if (card.logAt && details.length === 1) card.captioned = true
      } else if (!current.receipts && card.advanceFrom) {
        const amount = counters.find(c => c.kind === 'advancement')!.amount
        const via = card.advanceFrom !== 'pool' && card.advanceFrom.id && cards[card.advanceFrom.id]?.title
        const unit = L.counter(amount, 'advancement')
        claim(card, unique(({ message }) => {
          if (amount === 1 && (message.key === 'Corp advances {server}' ||
              message.key === 'Corp advances {card}' && !!known && mentionsCard(message, known))) return true
          if (!via) return false
          const action = counterAction(message, via, unit)
          return action?.key === 'Corp places {counter} on a facedown card' ||
            action?.key === 'Corp places {counter} on {card}' && !!known && mentionsCard(action, known)
        }))
      } else if (!current.receipts && known && counters.length === 1) {
        const { kind, amount } = counters[0]
        if (kind === 'power' || kind === 'virus' || kind === 'agenda') {
          const unit = L.counter(Math.abs(amount), kind)
          const counter = msg(amount > 0 ? '+{0}' : '−{0}', unit)
          const caption = L.source(known, named('{counter} ({n} total)', { counter, n: face.counters?.[kind] ?? 0 }))
          claim(card, unique(({ raw, message }) => {
            if (raw === caption.raw) return true
            if (amount >= 0) return false
            const action = counterAction(message, known, unit)
            return !!action?.key.startsWith(side === 'runner' ? 'Runner spends ' : 'Corp spends ')
          }), details.length === 1)
        }
      }
      if (!current.receipts && known && a?.strength !== face.strength) {
        const boost = events.findLast(e => e.kind === 'run' && e.boost?.source === uid)
        const caption = boost && current.logCount !== undefined && lines[boost.at - current.logCount + lines.length - 1]
        if (boost && caption && caption.kind === 'economy' && mentionsCard(caption.message, known))
          card.logAt = boost.at
        else if (!boost && leavingEncounter && a?.strength !== undefined && face.strength !== undefined && face.strength < a.strength) {
          const finish = changes.findLast(c => c.break?.full && c.break.source.uid === uid)
          if (finish?.break && old.get(finish.break.ice.uid)?.face.subs?.some(s => s.broken)) card.logAt = finish.logAt
        }
      }
      if (suppressionChanged) card.suppression = face.suppressed ? 'off' : 'on'
      if (edit) card.subroutines = edit
      if (strength) card.strength = strength
      // A reveal can show the same art without rezzing. Cards entering
      // play already rezzed have their own install motion.
      if (!moved && !host && area === 'root' && a && !!a.rezzed !== !!face.rezzed)
        card.rootPower = { from: a, viewer: current.side }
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
  const events = groupBreaks(boardEvents(previous, current))
  for (const event of events) {
    const first = changes.length
    const logMessage = eventMessage(current, event)
    if (event.boosts) boosted = event.boosts[0].source
    const side = 'side' in event ? event.side : 'runner'
    const pulse = (target: Target, message?: Message) =>
      changes.push({ side, target, ...(message && labeled(message)) })
    const fromLog = (target: Target, fallback?: Message) =>
      changes.push({ side, target, ...receipt(logMessage, fallback) })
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
        const name = cause?.type === 'identity' ? identityName(cause.title) : cause?.title
        changes.push({ side, target: destination,
          ...labeled(cause ? join([cardName(cause.title), path]) : path),
          ...compact(name ? join([path, cardName(name)]) : path) })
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
      case 'forfeit':
        changes.push({ side: event.side, target: 'score', ...labeled(msg('Forfeits {0}', print(event.id))), destination: 'removed' })
        break
      case 'play': {
        const play: BoardChange = { side: event.side, target: 'resolving', ...labeled(msg('Plays {0}', print(event.id))), played: event.id }
        if (event.uid) plays.set(event.uid, play)
        changes.push(play)
        break
      }
      case 'resolve': {
        const { side, id, uid, destination } = event
        // A play can finish immediately or resume after several decisions.
        // Only combine the two receipts for the same physical copy.
        const play = plays.get(uid)
        if (play) {
          play.destination = destination
          play.target = destination
          plays.delete(uid)
        } else if (current.receipts) {
          const anchor = current.boardReceipts?.findLast(r => r.kind === 'resolve' && r.uid === uid)
          changes.push({ side, target: destination, uid, ...labeled(print(id)), destination,
            ...(anchor && { logAt: anchor.at }) })
        } else {
          // A paused play can resolve silently after its final instruction.
          // Only follow an explicit source clause in this decision, never
          // the name of a target, draw or card played on a previous step.
          const index = event.at - (current.logCount ?? 0) + current.log.length - 1
          const message = current.logMessages?.[index]?.message
          const attributed = event.at > (previous.logCount ?? Infinity) && message?.key === '@join' &&
            Object.entries(message.args ?? {}).some(([slot, part]) => slot !== '0' && typeof part === 'object' &&
              part.key === '@card' && part.args?.[0] === cards[id].title)
          changes.push({ side, target: destination, uid, ...labeled(print(id)), destination,
            ...(attributed && { logAt: event.at }) })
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
        break
      }
      case 'trash': {
        const trash = event.id ? msg('Trashed {0}', print(event.id)) : logMessage?.message
        if (event.removed) pulse('removed', trash ? join([trash, msg('Removed from game')]) : msg('Removed from game'))
        else if (event.id) pulse('discard', trash)
        else fromLog('discard')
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
      if (!event.offset) change.logAt = event.at
      else if (!change.logAt && current.receipts) {
        // A reveal records the copy entering the hand, independently of
        // whether the viewer was allowed to see its new hand handle.
        if (event.kind === 'transfer' && event.revealed) {
          change.logAt = current.boardReceipts?.find(r => r.kind === 'transfer' && r.side === side &&
            r.eventAt === event.at && r.offset === event.offset)?.at
        }
        if (event.kind === 'return') change.logAt = current.boardReceipts?.find(r =>
          r.kind === 'move' && r.uid === event.uid && r.at > (previous.logCount ?? 0))?.at
        if (!change.logAt) change.standalone = 'silent ' + event.kind
      }
    }
  }
  return { toHand, toDeck, boosted, events }
}

// A limit can also change with the passage of time or several simultaneous
// modifiers. Only a single recorded change on the contributing slot owns it.
function modifierOwner(uid: string, events: BoardEvent[], current: View, previous: View) {
  const change = events.filter(e => !e.offset && (
    ((e.kind === 'trash' || e.kind === 'install' || e.kind === 'return' || e.kind === 'remove' ||
      e.kind === 'addToScore' || e.kind === 'score' || e.kind === 'steal' || e.kind === 'forfeit') && e.uid === uid) ||
    (e.kind === 'damage' && e.type === 'core' && e.sourceUid === uid)))
  if (change.length === 1) return change[0].at
  const facts = current.boardReceipts?.filter(r => (r.kind === 'counter' || r.kind === 'rez' || r.kind === 'derez') &&
    r.uid === uid && r.at > (previous.logCount ?? 0))
  if (facts?.length === 1) return facts[0].at
}

function handLimitFeedback(previous: View, current: View, side: Side, events: BoardEvent[]): BoardChange {
  const { handSize: from, handSizeSources: before } = previous[side]
  const { handSize: to, handSizeSources: after } = current[side]
  // A counter can grow on an existing card, or a modifier can disappear
  // entirely. Match the copy, not its title or the timing of a nearby play.
  const effects = new Map<string, { id: string; uid: string; amount: number }>()
  for (const m of before ?? []) effects.set(m.uid, { ...m, amount: -m.amount })
  for (const m of after ?? []) effects.set(m.uid, { ...m, amount: m.amount + (effects.get(m.uid)?.amount ?? 0) })
  const changes = [...effects.values()].filter(m => m.amount)
  const damage: DamageHit[] = []
  if (side === 'runner') for (const e of events) if (e.kind === 'damage' && e.type === 'core') damage.push(e)
  const core = damage.reduce((sum, hit) => sum + hit.amount, 0)
  const handLimit: HandLimitMotion = { from, to }
  const causes: Message[] = []
  // Old or skipped frames can be missing causes. Only send a trail when
  // a single public source explains the entire change.
  if (changes.reduce((sum, m) => sum + m.amount, -core) === to - from) {
    const combined = changes.length + Number(!!core) > 1
    for (const { id, uid, amount } of changes) {
      const card = cards[id]
      const name = card.type === 'identity' ? identityName(card.title) : card.title
      causes.push(combined ? msg('{0} {1}', cardName(name), signed(amount)) : cardName(name))
      if (!combined) handLimit.source = { id, uid }
    }
    if (core) {
      causes.push(combined ? msg('{0} {1}', msg('Core damage'), signed(-core)) : msg('Core damage'))
      if (!combined && damage.length === 1 && damage[0].source)
        handLimit.source = { id: damage[0].source, uid: damage[0].sourceUid }
    }
  }
  return { side, target: 'hand', handLimit,
    ...labeled(join([msg('{0} {1}', msg('Hand limit'), to), ...causes])),
    ...compact(join([msg('{0} {1}', msg('Limit'), to), ...causes])) }
}

function clickFeedback(previous: View, current: View, side: Side, nextTurn: boolean): BoardChange | undefined {
  const from = previous[side].clicks, to = current[side].clicks
  const steps = current.clickChanges?.filter(c => c.side === side)
  // The refresh belongs to Shift. Start-of-turn effects such as Otto
  // Campaign begin at the refreshed balance, including any modifiers.
  if (nextTurn && current.active !== side) return
  if (steps?.some(c => c.source)) {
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
      const label = join(steps.map(c => withSource(clickAmount(c.amount), c.source?.id)), ' → ')
      const short = msg('{0} clicks', steps.map(c => signed(c.amount)).join(' → '))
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

export function boardChanges(previous: View, current: View): BoardChange[] {
  if (previous === current || previous.side !== current.side ||
      (current.logCount ?? Infinity) < (previous.logCount ?? 0)) return []
  const changes: BoardChange[] = []
  const now = locations(current)
  const { toHand, toDeck, boosted, events } = resolvedChanges(previous, current, changes, now)
  const lines = newLogMessages(previous, current)
  cardChanges(previous, current, changes, now, events, lines, boosted)
  const nextTurn = previous.turn !== current.turn || previous.active !== current.active
  for (const side of sides) {
    const before = previous[side]
    const after = current[side]
    const pulse = (target: Target, message?: Message) => changes.push({
      side, target, ...(message && { ...labeled(message), standalone: target + ' balance' }),
    })
    const clicks = clickFeedback(previous, current, side, nextTurn)
    if (current.receipts && clicks?.label) {
      const facts = current.boardReceipts?.flatMap(r => (r.kind === 'clicks' || r.kind === 'clickCost') &&
        r.side === side && r.at > (previous.logCount ?? 0) ? [r] : [])
      if (clicks.clicks && facts?.length && facts.reduce((sum, r) => sum + r.amount, 0) === clicks.clicks.to - clicks.clicks.from) {
        // A Double and an ability it triggers can both change the click
        // balance. Preserve each caption even with just one path on the mat.
        if (facts.length === 1) {
          clicks.logAt = facts[0].at
          if (facts[0].kind === 'clicks') clicks.captioned = true
        } else clicks.parts = facts.map(f => ({
          side, target: 'clicks', ...labeled(clickAmount(f.amount)), logAt: f.at, captioned: f.kind === 'clicks',
        }))
      } else if (nextTurn && !clicks.clicks) {
        const turn = lines.findLastIndex(l => l.turn === current.turn && l.side === side)
        if (turn >= 0 && current.logCount) clicks.logAt = current.logCount - lines.length + turn + 1
        else clicks.standalone = 'click refresh'
      } else clicks.standalone = 'click balance'
    } else if (clicks?.label && clicks.clicks && (clicks.clicks.effects?.length ?? 1) === 1) {
      const { from, to, effects } = clicks.clicks
      const source = effects?.[0].source
      const delta = to - from
      const spent = side === 'runner' ? 'Runner spends {clicks}' : 'Corp spends {clicks}'
      const changed = L.changeClicks(side, delta).key
      if (lines.some(({ message }) => {
        const head = message.key === '@join' ? message.args?.[0] : message
        if (typeof head !== 'object' || (head.key !== changed && !(delta < 0 && head.key.startsWith(spent)))) return false
        const amount = head.args?.clicks
        return typeof amount === 'object' && amount.args?.n === Math.abs(delta) &&
          (!source || mentionsCard(message, cards[source.id].title))
      })) clicks.captioned = true
    }
    if (clicks) changes.push(clicks)
    // Card searches and older recordings can change counts without a receipt.
    // Report the net changes without guessing the card or its origin.
    const hand = after.hand.length - before.hand.length
    const deck = after.deck - before.deck
    if (hand) pulse('hand', hand > toHand[side] ? msg('{0} {1}', msg(side === 'corp' ? 'HQ' : 'Grip'), signed(hand)) : undefined)
    if (deck) pulse('deck', deck > toDeck[side] ? msg('{0} {1}', msg(side === 'corp' ? 'R&D' : 'Stack'), signed(deck)) : undefined)
    if (before.handSize !== after.handSize) {
      const limit = handLimitFeedback(previous, current, side, events)
      const uid = limit.handLimit?.source?.uid
      const core = events.filter(e => e.kind === 'damage' && e.type === 'core' &&
        side === 'runner' && e.amount === before.handSize - after.handSize)
      if (core.length === 1 && !before.handSizeSources?.length && !after.handSizeSources?.length) limit.logAt = core[0].at
      else if (uid) limit.logAt = modifierOwner(uid, events, current, previous)
      if (!limit.logAt) limit.standalone = 'hand limit'
      changes.push(limit)
    }
    let points = after.points - before.points
    const scores = changes.filter((c): c is BoardChange & { label: string } =>
      c.side === side && c.target === 'score' && !!c.label)
    // A card's value on entry can differ from the net change after
    // triggers. Keep each recorded award distinct from later points.
    const unknown = scores.filter(c => c.award?.points === undefined)
    for (const score of scores) {
      const value = score.award?.points
      if (value === undefined) continue
      appendLabel(score, agendaPointMessage(value))
      points -= value
    }
    if (unknown.length === 1) appendLabel(unknown[0], agendaPointMessage(points))
    else if (points) pulse('score', agendaPointMessage(points))
    if (before.goal !== after.goal) pulse('score', msg(after.goal === 1 ? '{0} point to win' : '{0} points to win', after.goal))
    if (side === 'runner' && (before.memory !== after.memory || before.maxMemory !== after.maxMemory)) {
      const { memory: from = 0, maxMemory: oldLimit = 0 } = before
      const { memory: to = 0, maxMemory: limit = 0 } = after
      // Losing a console can fill the last unit, or put the rig over its
      // limit and force a trash. Only the first case just ran out of room.
      const filled = from < oldLimit && to === limit && limit > 0
      const memory: BoardChange = { side, target: 'memory', memory: { from, to, oldLimit, limit, filled } }
      if (oldLimit !== limit) {
        Object.assign(memory, labeled(msg('Memory limit {0}', limit)))
        const delta = new Map<string, number>()
        for (const m of before.memorySources ?? []) delta.set(m.uid, -m.amount)
        for (const m of after.memorySources ?? []) delta.set(m.uid, (delta.get(m.uid) ?? 0) + m.amount)
        const changed = [...delta].filter(([, amount]) => amount)
        if (changed.length === 1 && changed[0][1] === limit - oldLimit)
          memory.logAt = modifierOwner(changed[0][0], events, current, previous)
        if (!memory.logAt) memory.standalone = 'memory limit'
      }
      changes.push(memory)
    }
  }
  if (nextTurn) changes.push({ side: current.active, target: 'turn' })
  const a = previous.run, b = current.run
  if (a?.phase !== b?.phase || a?.position !== b?.position || a?.ice !== b?.ice || a?.server !== b?.server) {
    changes.push({ side: 'runner', target: 'run' })
    if (b) changes.push({ side: 'corp', target: 'server', server: b.server })
    if (b?.ice) changes.push({ side: 'corp', target: 'card', uid: b.ice })
  }
  if (differs(previous.mission?.progress, current.mission?.progress) ||
      differs(previous.mission?.targets, current.mission?.targets))
    changes.push({ side: current.side, target: 'mission', ...labeled(msg('Objective updated')), standalone: 'mission' })
  return changes
}
