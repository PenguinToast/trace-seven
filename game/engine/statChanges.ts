import type { CardAction, Side, StatChange } from '../types.ts'
import type { Piece } from './api.ts'
import type { Match } from './match.ts'
import type { History, EventRef } from './transcript.ts'
import { eventPosition } from './eventWindow.ts'
import { cardOrigin, originAction, projectOrigin, ruleOrigin, type LogOrigin } from './logOrigin.ts'
import { isVisible } from './projection.ts'
import { sampleCardStats } from './cardStats.ts'
import { samplePlayerStats } from './playerStats.ts'

type Stat = StatChange['stat']
type Value = StatChange['from']
export type Contribution = { action?: CardAction; source: Piece | { id: string; uid?: string } | string; value: number | string }
export type SampleStat = (stat: Stat, target: Piece | Side, value: Value, parts: Contribution[]) => void
type Part = { origin: LogOrigin; value: number | string }
type Sample = {
  stat: Stat; side: Side; uid?: string; private: boolean
  value: Value; parts: Map<string, Part>
}
type Direct = { origin: LogOrigin; amount?: number; part?: string }

const key = (stat: Stat, target: Piece | string) =>
  stat === 'mission' ? stat : stat + '/' + (typeof target === 'string' ? target : target.uid)

// Capture the modifier and its disclosure while the source is still in
// play. Removing a card can end its effect and change its handle at once.
function sample(g: Match, visit: (key: string, value: Sample) => void) {
  const record: SampleStat = (stat, target, value, parts) => {
    const uid = typeof target === 'string' ? undefined : target.uid
    const side = typeof target === 'string' ? target : target.owner
    const privateTarget = typeof target !== 'string' && stat !== 'suppression' && !isVisible('spectator', target)
    const bySource = new Map<string, Part>()
    for (const { source, value, action } of parts) {
      const id = action ? 'effect/' + action.key : typeof source === 'string' ? source : source.uid ?? source.id
      const previous = bySource.get(id)
      if (previous && typeof previous.value === 'number' && typeof value === 'number') previous.value += value
      else {
        const origin = typeof source === 'string' ? ruleOrigin(source) :
          'zone' in source ? g.resources.cardOrigin(source) : { ...cardOrigin(source, undefined, source.uid), action }
        bySource.set(id, { origin, value })
      }
    }
    visit(key(stat, target), { stat, side, uid, value, private: privateTarget, parts: bySource })
  }
  samplePlayerStats(g, record)
  sampleCardStats(g, record)
  const mission = g.missionState
  if (mission) record('mission', g.active, mission, [{ source: 'mission-' + mission.id, value: JSON.stringify(mission) }])
}

// Continuous effects have a value at each decision, but may have no
// activation or payment. Evaluate their actual contributors once for all
// seats. Direct changes supply their entry at the point of resolution.
export class StatTracker {
  private before = new Map<string, Sample>()
  private direct = new Map<string, Direct[]>()
  private lifecycle = new Map<string, EventRef | null>()
  private awards = new Map<Side, Map<string, number>>()

  constructor(g: Match) {
    sample(g, (key, value) => this.before.set(key, value))
  }

  activate(uid: string, entry: EventRef) {
    this.lifecycle.set(uid, this.lifecycle.has(uid) ? null : entry)
  }

  award(side: Side, uid: string, points: number) {
    const awards = this.awards.get(side) ?? new Map<string, number>()
    awards.set(uid, (awards.get(uid) ?? 0) + points)
    this.awards.set(side, awards)
  }

  link(stat: Stat, target: Piece | string, origin: LogOrigin, amount?: number, part?: string) {
    const k = key(stat, target)
    const links = this.direct.get(k) ?? []
    links.push({ origin, amount, part })
    this.direct.set(k, links)
  }

  finish(g: Match, histories: History[]) {
    sample(g, (key, after) => {
      const before = this.before.get(key)
      if (!before) return
      const { stat, side, uid, value: to } = after
      let from = before.value
      if (from === to && stat !== 'points' && stat !== 'handSize' && stat !== 'maxMemory') return
      const deducted = new Map(stat === 'points' ? this.awards.get(side) : undefined)
      if (typeof from === 'number') for (const award of deducted.values()) from += award
      if (from === to && (stat !== 'handSize' && stat !== 'maxMemory' || !this.lifecycle.size && !this.direct.has(key))) return
      if (typeof from === 'object' && JSON.stringify(from) === JSON.stringify(to)) return
      const emit = (next: Value, origin: LogOrigin) => {
        const action = originAction(origin)
        for (const h of histories) {
          if ((before.private || after.private) && !h.hasSeatView(side)) continue
          h.statChanges!.push({ stat, side, ...(uid && { uid }), from, to: next,
            ...(action && { action }), cause: projectOrigin(origin, h.viewer) } as StatChange)
        }
        from = next
      }
      const links = this.direct.get(key) ?? []
      if (links.length === 1 && links[0].amount === undefined) return emit(to, links[0].origin)
      const steps: { origin: LogOrigin; amount: number }[] = []
      for (const { origin, amount, part } of links) {
        if (!amount) continue
        steps.push({ amount, origin })
        if (part) deducted.set(part, (deducted.get(part) ?? 0) + amount)
      }

      const changed: LogOrigin[] = []
      for (const id of new Set([...before.parts.keys(), ...after.parts.keys(), ...deducted.keys()])) {
        const a = before.parts.get(id), b = after.parts.get(id)
        const prior = a?.value ?? 0
        const base = typeof prior === 'number' ? prior + (deducted.get(id) ?? 0) : prior
        const value = b?.value ?? 0
        if (base === value) continue
        const part = b ?? a
        if (!part) continue
        // Only the explicit activation/removal of the contributor can
        // own its appearance/disappearance. A counter on that copy
        // cannot claim an independent modifier.
        const entry = (!a || !b) && this.lifecycle.get(id)
        if (entry && typeof base === 'number' && typeof value === 'number' &&
            (stat === 'handSize' || stat === 'maxMemory')) {
          steps.push({ amount: value - base, origin: { entry } })
        } else changed.push(part.origin)
      }
      // A console can raise the limit before its own core damage lowers
      // it. Keep the two links in resolution order, local to each viewer.
      if (steps.length > 1 && steps.every(s => 'entry' in s.origin)) {
        const history = histories.find(h => h.viewer === 'omni') ?? histories[0]
        const ordinal = ({ origin }: Direct) => 'entry' in origin
          ? eventPosition(history, origin.entry.events?.[history.viewer]) ?? origin.entry[history.viewer] : 0
        steps.sort((a, b) => ordinal(a) - ordinal(b))
      }
      for (const { amount, origin } of steps) if (typeof from === 'number') emit(from + amount, origin)
      if (from === to) return
      if (changed.length === 1) return emit(to, changed[0])
      const cards = changed.flatMap(origin => 'visible' in origin ? [origin] : [])
      // An intrinsic instruction can change without changing its count.
      const intrinsic = uid && stat === 'subroutines' && after.parts.get(uid)
      emit(to, cards.length ? cards : intrinsic ? intrinsic.origin : ruleOrigin(g.ruleOrigin))
    })
  }
}
