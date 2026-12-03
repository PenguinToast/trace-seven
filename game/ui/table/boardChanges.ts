import { agendaPoints, type Award } from './agendaFeedback.ts'
import { damageCalculation } from './damageCalculation.ts'
import { drawnCards } from './drawFeedback.ts'
import { breakCaption, groupBreaks } from './breakFeedback.ts'
import { cards } from '../../catalog.ts'
import { boardEvents, eventCaption } from '../../logEvents.ts'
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

export function runCaption(result: RunOutcome, previous: View, current: View) {
  const site = current.servers.find(s => s.id === result.server) ?? previous.servers.find(s => s.id === result.server)
  const source = result.sourceId && cards[result.sourceId]
  const name = source && (source.type === 'identity' ? identityName(source.title) : source.title)
  const summary = result.kind === 'success' ? 'Run successful'
    : result.kind === 'jack' ? 'Jacked out'
    : name ? 'Stopped by ' + name : 'Run ended'
  return site ? site.label + ' · ' + summary : summary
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

function counterLabel({ kind, amount }: CounterDelta) {
  if (kind === 'credit') return signed(amount) + '₡ held'
  const counter = Math.abs(amount) === 1 ? ' counter' : ' counters'
  const unit = kind === 'badPub' ? 'bad publicity' + counter : kind === 'agenda' ? 'agenda' + counter : kind
  return signed(amount) + ' ' + unit
}

function cardChanges(previous: View, current: View, changes: BoardChange[], now: Map<string, Spot>, boosted?: string) {
  const old = locations(previous)
  const leavingEncounter = previous.run?.phase === 'encounter-ice' &&
    (current.run?.phase !== 'encounter-ice' || current.run.ice !== previous.run.ice)
  const purged = changes.some(c => c.purge?.length) ? changes.flatMap(c => c.purge ?? []) : undefined
  const sockets = new Map<string, BoardChange>()
  function pulse({ side, area, surface, site, face }: Spot, label?: string, moved = false, counters?: CounterDelta[]) {
    const card: BoardChange = { side, target: 'card', uid: surface, label }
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
    const details: string[] = []
    let strength: StrengthChange | undefined
    if (moved && !host && site) {
      const verb = before?.site ? 'Moved to ' : 'Installed · '
      details.push(verb + site.label)
    }
    if (host && host.uid !== before?.host?.uid) details.push('Hosted on ' + (title(host) || 'facedown card'))
    if (face.rezzed && !a?.rezzed) details.push('Rezzed')
    if (a && !moved) {
      if (a.rezzed && !face.rezzed) details.push('Derezzed')
      else if ((a.face ?? 0) !== (face.face ?? 0)) details.push('Flipped')
      else if (a.rezzed === face.rezzed && (a.id !== face.id || a.facedown !== face.facedown))
        details.push(!face.id || face.facedown ? 'Facedown' : 'Faceup')
      if (a.strength !== undefined && face.strength !== undefined && a.strength !== face.strength) {
        details.push(signed(face.strength - a.strength) + ' strength')
        // A breaker activation has its own step-by-step roll. Expiring
        // temporary modifiers as we pass the ice isn't another activation.
        if (!host && !leavingEncounter && uid !== boosted && a.id && a.id === face.id &&
            (area === 'ice' ? a.rezzed && face.rezzed : area === 'rig' && !a.facedown && !face.facedown))
          strength = { from: a.strength, to: face.strength }
      }
      if (site && a.advancement !== undefined && face.advancement !== undefined && a.advancement !== face.advancement)
        details.push('Needs ' + face.advancement + ' advancements')
      if (face.iceTypes && a.iceTypes && differs(a.iceTypes, face.iceTypes))
        details.push(face.iceTypes.join(' / ') || 'Ice types removed')
    }
    // Counters normally clear on leaving play. Don't describe that reset
    // as an activation or a payment by the former card.
    const counters = counterDeltas(area === before?.area ? a : undefined, face)
    for (const delta of counters)
      if (delta.kind !== 'credit' || !current.resources) details.push(counterLabel(delta))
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
      details.push(edit.caption)
      if (edit.repeated) details.push(edit.repeated)
    }
    const suppressionChanged = !moved && !host && !!a?.suppressed !== !!face.suppressed
    if (moved || details.length || subsChanged || counters.length || suppressionChanged) {
      const hidden = area === 'ice' && !host ? 'Ice' : 'Facedown card'
      // Derezzing hides the new face, but the card that just powered down
      // was public. Don't transfer that name across a move or a later change.
      const known = title(face) || (!moved && a?.rezzed && !face.rezzed && title(a))
      const name = known || (site && !moved ? hidden + ' · ' + site.label : hidden)
      // Keep individual losses in history. The sweep replaces only the
      // virus animation, so a simultaneous derez or other change still flashes.
      const swept = purged?.some(p => p.uid === face.uid) && counters.some(d => d.kind === 'virus' && d.amount < 0)
      const remaining = swept ? counters.filter(d => d.kind !== 'virus') : counters
      const card = pulse(spot, details.length ? [name, ...details].join(' · ') : undefined, moved, remaining)
      if (suppressionChanged) card.suppression = face.suppressed ? 'off' : 'on'
      if (edit) {
        card.subroutines = edit
        if (edit.source) card.label = edit.source + ' → ' + card.label
      }
      if (strength) card.strength = strength
      // A reveal can show the same art without rezzing. Cards entering
      // play already rezzed have their own install motion.
      if (!moved && !host && area === 'root' && a && !!a.rezzed !== !!face.rezzed)
        card.rootPower = { from: a, viewer: current.side }
      if (swept && !remaining.length && details.length === 1 && !moved && !subsChanged) card.swept = true
      if (site && !face.id && details.length === 1 && counters[0]?.kind === 'advancement') {
        const amount = counters[0].amount
        card.compactLabel = site.label + ' · ' + signed(amount) + (Math.abs(amount) === 1 ? ' counter' : ' counters')
      }
    }
  }
  for (const site of current.servers) {
    const a = previous.servers.find(s => s.id === site.id)
    // Identification is once per turn, even if the same central was
    // marked last turn and the intervening clear wasn't displayed.
    if (site.marked && (!a?.marked || previous.turn !== current.turn || previous.active !== current.active)) {
      changes.push({ side: 'runner', target: 'mark', server: site.id, label: 'Marked ' + site.label })
    }
    // Compare only surviving ice; installing or removing inner ice shifts
    // indices without swapping the surviving pieces.
    const protects = (spot?: Spot) => spot?.site?.id === site.id && !spot.host && spot.area === 'ice'
    const was = a?.ice.filter(f => protects(now.get(f.uid))) ?? []
    const kept = site.ice.filter(f => protects(old.get(f.uid)))
    const swapped = kept.filter((f, i) => f.uid !== was[i]?.uid)
    if (swapped.length) {
      changes.push({ side: 'corp', target: 'server', server: site.id, label: 'Ice reordered · ' + site.label })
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
    if (event.boosts) boosted = event.boosts[0].source
    const pulse = (target: Target, label?: string) =>
      changes.push({ side: 'side' in event ? event.side : 'runner', target, label })
    switch (event.kind) {
      case 'psi': {
        const comparison = event.corp === event.runner ? ' = ' : ' ≠ '
        const compactLabel = 'Psi · Corp ' + event.corp + comparison + 'Runner ' + event.runner
        changes.push({ side: 'corp', target: 'card', uid: event.uid, bidResult: true, psi: event, compactLabel,
          label: eventCaption(current, event) ?? cards[event.id].title + ' · ' + compactLabel })
        break
      }
      case 'trace': {
        const totals = (event.base + event.corp) + '–' + (event.link + event.runner)
        const compactLabel = (event.success ? 'Trace hit ' : 'Evaded ') + totals + ' · ' + cards[event.id].title
        changes.push({ side: 'runner', target: 'card', uid: event.uid, bidResult: true, compactLabel,
          label: eventCaption(current, event) ?? compactLabel })
        break
      }
      case 'prevent': {
        const source = cards[event.id].title
        const blocked = event.intercept === 'encounter' ? 'Ability blocked' : 'Stop prevented'
        // A removal already puts the card's name on the next line.
        const removed = events.some(e => e.kind === 'remove' && e.uid === event.uid && e.id === event.id)
        changes.push({ side: event.side, target: 'card', uid: event.uid, prevention: true,
          label: event.effect + ' · ' + source,
          ...(event.intercept && { compactLabel: removed ? blocked : blocked + ' · ' + source }) })
        break
      }
      case 'damage': {
        const source = event.source ? ' · ' + cards[event.source].title : ''
        const formula = damageCalculation(event)
        pulse('hand', event.amount + ' ' + event.type + ' damage' + source + (formula ? ' · ' + formula : ''))
        break
      }
      case 'return': {
        const { side, destination, id, source } = event
        if (destination === 'hand') toHand[side]++
        else toDeck[side]++
        const ice = !id && previous.servers.some(s => s.ice.some(f => f.uid === event.uid))
        const name = id ? cards[id].title : ice ? 'Unrezzed ice' : 'Facedown card'
        const zone = pileName(side, destination)
        const cause = source && source !== id ? ' · ' + cards[source].title : ''
        const compactLabel = name + ' → ' + zone + cause
        changes.push({ side, target: destination, label: eventCaption(current, event) ?? compactLabel, compactLabel })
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
        const path = pileName(side, from) + ' → ' + pileName(side, destination)
        const cause = source ? cards[source] : undefined
        const name = cause?.type === 'identity' ? identityName(cause.title) : cause?.title
        changes.push({ side, target: destination,
          label: cause ? cause.title + ' · ' + path : path,
          compactLabel: name ? path + ' · ' + name : path })
        break
      }
      case 'draw':
        toHand[event.side] += event.count
        changes.push({
          side: event.side, target: 'hand', faces: drawnCards(event, current),
          label: 'Draws ' + event.count + (event.count === 1 ? ' card' : ' cards') + (event.source ? ' · ' + cards[event.source].title : ''),
        })
        pulse('deck')
        break
      case 'mulligan':
        pulse('hand', 'Takes a mulligan')
        pulse('deck')
        break
      case 'score':
      case 'addToScore':
      case 'steal': {
        const title = cards[event.id].title
        const label = event.kind === 'addToScore' ? 'Adds ' + title + ' to score area'
          : (event.kind === 'score' ? 'Scores ' : 'Steals ') + title
        changes.push({ side: event.side, target: 'score', label, award: event })
        break
      }
      case 'forfeit':
        changes.push({ side: event.side, target: 'score', label: 'Forfeits ' + cards[event.id].title, destination: 'removed' })
        break
      case 'play': {
        const play: BoardChange = { side: event.side, target: 'resolving', label: 'Plays ' + cards[event.id].title, played: event.id }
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
        } else changes.push({ side, target: destination, label: cards[id].title, destination })
        break
      }
      case 'install':
        // Corp and hosted installs have a destination and a seat-visible
        // caption in cardChanges. Don't repeat them as a play.
        if (event.side === 'runner' && event.id && !(event.uid && now.get(event.uid)?.host))
          changes.push({ side: event.side, target: 'other', label: 'Installs ' + cards[event.id].title, played: event.id })
        break
      case 'discard': pulse('discard', 'Discards ' + event.count); break
      case 'sabotage': {
        const { side, hq, rd, ids } = event
        const split = [hq && hq + ' HQ', rd && rd + ' R&D'].filter(Boolean).join(', ')
        const compactLabel = 'Sabotage ' + split
        changes.push({ side, target: 'discard', label: eventCaption(current, event) ?? compactLabel, compactLabel,
          faces: ids?.map((id, i) => ({ id, uid: 'sabotage-' + i })) })
        break
      }
      case 'trash': {
        const label = event.id ? 'Trashed ' + cards[event.id].title : eventCaption(current, event)
        pulse(event.removed ? 'removed' : 'discard', event.removed ? label + ' · Removed from game' : label)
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
        const deck = pileName(side, 'deck')
        const name = source && cards[source].title
        const compactLabel = 'Shuffled ' + (count ? count + ' into ' : '') + deck + (name ? ' · ' + name : '')
        toDeck[side] += count ?? 0
        changes.push({ side, target: 'deck', label: eventCaption(current, event) ?? compactLabel, compactLabel })
        break
      }
      case 'purge':
        changes.push({ side: event.side, target: 'purge', label: eventCaption(current, event), purge: event.removed })
        break
      case 'remove':
        if (event.id) changes.push({
          side: event.side, target: 'removed', label: cards[event.id].title, destination: 'removed',
        })
        else pulse('removed', eventCaption(current, event) ?? 'Card removed from game')
        break
      case 'aside': pulse('aside', eventCaption(current, event)); break
      case 'reveal': {
        const { ids, side, source } = event
        if (!ids?.length) {
          // Private looks and older replays have a log line only.
          pulse('other', eventCaption(current, event))
          break
        }
        const count = ids.length === 1 ? '1 card' : ids.length + ' cards'
        const label = 'Revealed ' + count + (source ? ' · ' + cards[source].title : '')
        changes.push({ side, target: 'other', label, revealed: ids,
          compactLabel: ids.length === 1 ? 'Revealed · ' + cards[ids[0]].title : label })
        break
      }
      case 'successfulRun':
      case 'run':
        // A standalone boost already appears in the live card deltas.
        if (event.kind === 'run' && event.boost) break
        if (event.outcome) changes.push({
          side: 'runner', target: 'run', label: runCaption(event.outcome, previous, current), outcome: event.outcome,
        })
        else if (event.kind === 'run' && event.replacement) {
          const { target, source } = event.replacement
          const site = current.servers.find(s => s.id === target)
          const compactLabel = site ? 'Breach ' + site.label + ' instead' : cards[source.id].title + ' · No breach'
          changes.push({ side: 'runner', target: 'run', compactLabel, label: eventCaption(current, event) ?? compactLabel })
        } else if (event.kind === 'run' && event.blockedSteal) {
          changes.push({ side: 'runner', target: 'run', blockedSteal: event.blockedSteal,
            label: eventCaption(current, event) ?? 'Can’t steal ' + cards[event.blockedSteal].title })
        } else if (event.kind === 'run' && event.break) {
          const { boosts, break: hit } = event
          const strength = boosts ? ' · Strength ' + boosts[0].from + ' → ' + boosts.at(-1)!.to : ''
          changes.push({ side: event.side, target: 'run', label: breakCaption(hit) + strength, break: hit })
        } else if (event.kind === 'run' && event.bypass)
          changes.push({ side: event.side, target: 'run', label: eventCaption(current, event), bypass: true })
        else pulse('run', eventCaption(current, event))
        break
    }
  }
  return { toHand, toDeck, boosted, events }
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
  const causes: string[] = []
  // Old or skipped frames can be missing causes. Only send a trail when
  // a single public source explains the entire change.
  if (changes.reduce((sum, m) => sum + m.amount, -core) === to - from) {
    const combined = changes.length + Number(!!core) > 1
    for (const { id, uid, amount } of changes) {
      const card = cards[id]
      const name = card.type === 'identity' ? identityName(card.title) : card.title
      causes.push(name + (combined ? ' ' + signed(amount) : ''))
      if (!combined) handLimit.source = { id, uid }
    }
    if (core) {
      causes.push('Core damage' + (combined ? ' ' + signed(-core) : ''))
      if (!combined && damage.length === 1 && damage[0].source)
        handLimit.source = { id: damage[0].source, uid: damage[0].sourceUid }
    }
  }
  const cause = causes.length ? ' · ' + causes.join(' · ') : ''
  return { side, target: 'hand', handLimit, label: 'Hand limit ' + to + cause, compactLabel: 'Limit ' + to + cause }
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
      const label = steps.map(c => signed(c.amount) + (Math.abs(c.amount) === 1 ? ' click' : ' clicks') +
        (c.source ? ' · ' + cards[c.source.id].title : '')).join(' → ')
      const compactLabel = steps.map(c => signed(c.amount)).join(' → ') + ' clicks'
      return { side, target: 'clicks', clicks: { from: start, to, effects: steps }, label, compactLabel }
    }
  }
  if (nextTurn) {
    const usual = side === 'runner' ? 4 : 3
    return { side, target: 'clicks', label: to === usual ? undefined : to + (to === 1 ? ' click left' : ' clicks left') }
  }
  if (from === to) return
  const delta = to - from
  const routine = delta === -1 && previous.phase === 'action' && previous.active === side
  return { side, target: 'clicks', clicks: { from, to },
    label: routine ? undefined : signed(delta) + (Math.abs(delta) === 1 ? ' click' : ' clicks') }
}

export function boardChanges(previous: View, current: View): BoardChange[] {
  if (previous === current || previous.side !== current.side ||
      (current.logCount ?? Infinity) < (previous.logCount ?? 0)) return []
  const changes: BoardChange[] = []
  const now = locations(current)
  const { toHand, toDeck, boosted, events } = resolvedChanges(previous, current, changes, now)
  cardChanges(previous, current, changes, now, boosted)
  const nextTurn = previous.turn !== current.turn || previous.active !== current.active
  for (const side of sides) {
    const before = previous[side]
    const after = current[side]
    const pulse = (target: Target, label?: string) => changes.push({ side, target, label })
    const clicks = clickFeedback(previous, current, side, nextTurn)
    if (clicks) changes.push(clicks)
    // Card searches and older recordings can change counts without a receipt.
    // Report the net changes without guessing the card or its origin.
    const hand = after.hand.length - before.hand.length
    const deck = after.deck - before.deck
    if (hand) pulse('hand', hand > toHand[side] ? (side === 'corp' ? 'HQ ' : 'Grip ') + signed(hand) : undefined)
    if (deck) pulse('deck', deck > toDeck[side] ? (side === 'corp' ? 'R&D ' : 'Stack ') + signed(deck) : undefined)
    if (before.handSize !== after.handSize) changes.push(handLimitFeedback(previous, current, side, events))
    let points = after.points - before.points
    const scores = changes.filter(c => c.side === side && c.target === 'score' && c.label)
    // A card's value on entry can differ from the net change after
    // triggers. Keep each recorded award distinct from later points.
    const unknown = scores.filter(c => c.award?.points === undefined)
    for (const score of scores) {
      const value = score.award?.points
      if (value === undefined) continue
      score.label += ' · ' + agendaPoints(value)
      points -= value
    }
    if (unknown.length === 1) unknown[0].label += ' · ' + agendaPoints(points)
    else if (points) pulse('score', agendaPoints(points))
    if (before.goal !== after.goal) pulse('score', after.goal + (after.goal === 1 ? ' point to win' : ' points to win'))
    if (side === 'runner' && (before.memory !== after.memory || before.maxMemory !== after.maxMemory)) {
      const { memory: from = 0, maxMemory: oldLimit = 0 } = before
      const { memory: to = 0, maxMemory: limit = 0 } = after
      // Losing a console can fill the last unit, or put the rig over its
      // limit and force a trash. Only the first case just ran out of room.
      const filled = from < oldLimit && to === limit && limit > 0
      changes.push({ side, target: 'memory', memory: { from, to, oldLimit, limit, filled },
        label: oldLimit !== limit ? 'Memory limit ' + limit : undefined })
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
    changes.push({ side: current.side, target: 'mission', label: 'Objective updated' })
  return changes
}
