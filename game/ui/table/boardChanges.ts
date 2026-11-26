import { cards } from '../../catalog.ts'
import { newEvents } from '../../logEvents.ts'
import { sides } from '../../protocol.ts'
import type { Face, Server, Side, View } from '../../types.ts'
import { cardStats } from '../cards/cardStats.ts'
import { parseLog } from './logText.ts'

type Pile = 'hand' | 'score' | 'discard' | 'other'
type Target = Pile | 'card' | 'server' | 'deck' | 'clicks' | 'stats' | 'turn' | 'run' | 'mission'
export type BoardChange = { side: Side; target: Target; uid?: string; server?: string; label?: string }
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
    add(side, 'other', p.other)
    add(side, 'identity', [p.identity])
  }
  add('runner', 'rig', v.rig)
  for (const site of v.servers) {
    add('corp', 'ice', site.ice, site)
    add('corp', 'root', site.root, site)
  }
  return spots
}

function counterDeltas(before: Face | undefined, after: Face, trackedCredits: boolean) {
  const counts = (f?: Face) => new Map(cardStats(f ?? { uid: '' }).map(s => [s.kind, s.count ?? 0]))
  const old = counts(before)
  const now = counts(after)
  const changes: string[] = []
  for (const kind of new Set([...old.keys(), ...now.keys()])) {
    const delta = (now.get(kind) ?? 0) - (old.get(kind) ?? 0)
    if (!delta || (kind === 'credit' && trackedCredits)) continue
    const unit = kind === 'badPub' ? 'bad publicity' : kind === 'credit' ? 'hosted ₡' :
      kind === 'agenda' ? (Math.abs(delta) === 1 ? 'agenda counter' : 'agenda counters') : kind
    changes.push(signed(delta) + ' ' + unit)
  }
  return changes
}

function cardChanges(previous: View, current: View, changes: BoardChange[]) {
  const old = locations(previous)
  const now = locations(current)
  function pulse({ side, area, surface, site }: Spot, label?: string, moved = false) {
    changes.push({ side, target: 'card', uid: surface, label })
    if (moved && site) changes.push({ side: 'corp', target: 'server', server: site.id })
    if (area === 'score' || area === 'hand' || area === 'discard' || area === 'other')
      changes.push({ side, target: area })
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
      if (a.strength !== undefined && face.strength !== undefined && a.strength !== face.strength)
        details.push(signed(face.strength - a.strength) + ' strength')
      if (site && a.advancement !== undefined && face.advancement !== undefined && a.advancement !== face.advancement)
        details.push('Needs ' + face.advancement + ' advancements')
      if (face.iceTypes && a.iceTypes && differs(a.iceTypes, face.iceTypes))
        details.push(face.iceTypes.join(' / ') || 'Ice types removed')
    }
    // Counters normally clear on leaving play. Don't describe that reset
    // as an activation or a payment by the former card.
    if (face.counters || a?.counters)
      details.push(...counterDeltas(moved && area !== before?.area ? undefined : a, face, !!current.resources))
    const subsChanged = a?.subs?.length !== face.subs?.length || face.subs?.some((s, i) => {
      const t = a?.subs?.[i]
      return s.label !== t?.label || s.broken !== t.broken || s.fired !== t.fired
    })
    if (moved || details.length || subsChanged || a?.counters?.credit !== face.counters?.credit) {
      const hidden = area === 'ice' && !host ? 'Ice' : 'Facedown card'
      const name = title(face) || (site && !moved ? hidden + ' · ' + site.label : hidden)
      pulse(spot, details.length ? [name, ...details].join(' · ') : undefined, moved)
    }
  }
  for (const site of current.servers) {
    const a = previous.servers.find(s => s.id === site.id)
    if (!!a?.marked !== !!site.marked) {
      changes.push({ side: 'runner', target: 'server', server: site.id, label: site.marked ? 'Marked ' + site.label : undefined })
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
function resolvedChanges(previous: View, current: View, changes: BoardChange[]) {
  let gripLoss = 0
  const draws = { corp: 0, runner: 0 }
  for (const line of newEvents(previous, current)) {
    if (gripLoss && line.startsWith('Trashed ')) {
      gripLoss--
      continue // DamageFeedback already lists each of these cards.
    }
    gripLoss = Number(/^Runner suffers (\d+) (net|meat|core) damage/.exec(line)?.[1] ?? 0)
    if (gripLoss) {
      changes.push({ side: 'runner', target: 'hand', label: line.slice('Runner suffers '.length) })
      continue
    }
    const player = /^(corp|runner) (.+)$/i.exec(line)
    if (player) {
      const side = player[1].toLowerCase() as Side
      const action = player[2]
      const label = action[0].toUpperCase() + action.slice(1)
      if (/^(draws |takes a mulligan)/.test(action)) {
        draws[side] += Number(/^draws (\d+)/.exec(action)?.[1] ?? 0)
        changes.push({ side, target: 'hand', label }, { side, target: 'deck' })
      } else if (/^(scores|steals|forfeits) /.test(action)) {
        // The printed points in the log can differ from the effective gain.
        changes.push({ side, target: 'score', label: label.split(' · ')[0] })
      } else if (/^(plays|reveals) /.test(action) || (side === 'runner' && action.startsWith('installs '))) {
        changes.push({ side, target: 'other', label })
      } else if (/^(discards |purges |shuffles )/.test(action)) {
        const target = action.startsWith('discards') ? 'discard' : action.startsWith('shuffles') ? 'deck' : 'stats'
        changes.push({ side, target, label })
      } else if (/^(runs |jacks out|redirects the run )/.test(action)) {
        changes.push({ side, target: 'run', label })
      }
    } else if (/^(Trashed |Removed |Set aside )| leaves the game$/.test(line)) {
      const id = parseLog(line).parts.find(p => p.id)?.id
      const side = id ? cards[id].side : line === 'Trashed a facedown card' ? 'corp' : current.active
      changes.push({ side, target: line.startsWith('Trashed ') ? 'discard' : 'other', label: line })
    } else if (/^(Access |Successful run |Run redirected |Encounter )/.test(line)) {
      changes.push({ side: 'runner', target: 'run', label: line })
    } else if (/ breaks \d+ subroutines?$| reveals /.test(line)) {
      changes.push({ side: parseLog(line).side ?? 'runner', target: 'run', label: line })
    } else if (line.includes(' · ')) {
      // An entire subroutine can fire and leave the encounter before
      // the next frame. The printed instruction identifies the ice.
      const first = parseLog(line).parts[0]
      if (first?.id && cards[first.id].type === 'ice')
        changes.push({ side: 'corp', target: 'run', label: line })
    }
  }
  return draws
}

export function boardChanges(previous: View, current: View): BoardChange[] {
  if (previous === current || previous.side !== current.side ||
      (current.logCount ?? Infinity) < (previous.logCount ?? 0)) return []
  const changes: BoardChange[] = []
  const draws = resolvedChanges(previous, current, changes)
  cardChanges(previous, current, changes)
  const nextTurn = previous.turn !== current.turn || previous.active !== current.active
  for (const side of sides) {
    const before = previous[side]
    const after = current[side]
    const pulse = (target: Target, label?: string) => changes.push({ side, target, label })
    const clicks = after.clicks - before.clicks
    if (nextTurn && current.active === side) {
      const usual = side === 'runner' ? 4 : 3
      pulse('clicks', after.clicks === usual ? undefined : after.clicks + (after.clicks === 1 ? ' click left' : ' clicks left'))
    } else if (clicks) {
      const routine = nextTurn || (clicks === -1 && previous.phase === 'action' && previous.active === side)
      pulse('clicks', routine ? undefined : signed(clicks) + (Math.abs(clicks) === 1 ? ' click' : ' clicks'))
    }
    // Card searches and returns can change counts without logging a draw.
    // Report the net changes without guessing the card or its origin.
    const hand = after.hand.length - before.hand.length
    const deck = after.deck - before.deck
    if (hand) pulse('hand', hand > draws[side] ? (side === 'corp' ? 'HQ ' : 'Grip ') + signed(hand) : undefined)
    if (deck) pulse('deck', deck > 0 ? (side === 'corp' ? 'R&D ' : 'Stack ') + signed(deck) : undefined)
    if (before.handSize !== after.handSize) pulse('hand', 'Hand limit ' + after.handSize)
    const points = after.points - before.points
    const scores = changes.filter(c => c.side === side && c.target === 'score' && c.label)
    if (scores.length === 1) scores[0].label += ' · ' + (points ? signed(points) : '0') + ' AP'
    else if (points) pulse('score', signed(points) + ' AP')
    if (before.goal !== after.goal) pulse('score', after.goal + ' AP to win')
    if (before.badPub !== after.badPub) pulse('stats', signed((after.badPub ?? 0) - (before.badPub ?? 0)) + ' bad publicity')
    if (before.memory !== after.memory || before.maxMemory !== after.maxMemory)
      pulse('stats', before.maxMemory !== after.maxMemory ? after.maxMemory + ' MU capacity' : undefined)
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
