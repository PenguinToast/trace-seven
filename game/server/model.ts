import { randomBytes } from 'node:crypto'
import { decks, type Deck } from '../catalog.ts'
import type { choose } from '../ai.ts'
import type { Side, Frame, View } from '../types.ts'
import { sides, retiredChapter } from '../protocol.ts'
import type { Brief, RoomInfo, ChatLine, HistoryPoint, Rewind, Snapshot } from '../protocol.ts'
import { getChapter, type Flags } from '../story/index.ts'
import { lessons } from '../story/lessons.ts'

// Room and Match are serialized verbatim. Return only the requesting seat's
// fields when preparing lobby, history and board views.
export const id = () => randomBytes(18).toString('base64url')
export type Seat = { owner: string; name: string; account?: boolean; ready: boolean; deck?: Deck }
export type Room = {
  id: string
  title: string
  private: boolean
  format: string
  seats: Partial<Record<Side, Seat>>
  match?: string
}
export type Match = Omit<Brief, 'side' | 'rematch' | 'share' | 'shared'> & {
  seats: Record<Side, Seat>
  head: number
  lessonPos?: number
  unguided?: boolean
  shares: Side[]
  votes: Side[]
  seed: string
  version: string
  memory: Parameters<typeof choose>[2]
  chat?: ChatLine[]
  rewind?: Rewind
}
export type Head = { rev: number; parent: number; side?: Side; frame: Frame }

export function seat(m: Match | Room, o: string) {
  return sides.find((s) => m.seats[s]?.owner === o)
}
export function scopedPoint(point: HistoryPoint, s: Side): HistoryPoint {
  if (point.side === s) return point
  return { ...point, label: point.side === 'corp' ? 'Corp decision' : 'Runner decision' }
}
// Journal practice can send choices from the whole campaign. Only earlier
// decisions belong to this match, and only declared choices may be stored.
export function priorChoices(chapter: number, submitted?: Flags): Flags {
  const flags: Flags = {}
  for (let n = 1; n < chapter; n++) {
    const choice = getChapter(n, flags).choice
    if (!choice) continue
    const option = choice.options.find((o) => o.value === submitted?.[choice.key])
    if (option) flags[choice.key] = option.value
  }
  return flags
}
export function matchChoices(m: Match): Flags | undefined {
  if (!m.chapter || m.storyFlags) return m.storyFlags
  // Earlier saves recorded the seats and decks. Recover the branches that
  // affect the guide, even when the original browser campaign is gone.
  const conduit = !!m.seats.runner.deck?.cards.conduit
  const mirror = m.seats.corp.deck?.identity === decks.mirror.identity
  const flags: Flags = {}
  if ([3, 6, 7, 8, 10].includes(m.chapter)) flags.route = conduit ? 'conduit' : 'docklands'
  if (m.chapter === 5) flags.custody = conduit ? 'decoy' : 'vault'
  if ([7, 9, 10].includes(m.chapter)) flags.custody = mirror ? 'decoy' : 'vault'
  if (m.chapter === 8) flags.record = mirror ? 'signed' : 'inside'
  if (m.chapter === 10) flags.address = m.seats.corp.owner === 'AI' ? 'renew' : 'seal'
  return flags
}
export function brief(m: Match, s: Side): Brief {
  const { id, room, title, at, revision, branch, winner, chapter, runId, level } = m
  return {
    id,
    room,
    title,
    at,
    revision,
    branch,
    winner,
    reason: m.reason,
    chapter,
    campaign: m.campaign,
    runId,
    storyFlags: matchChoices(m),
    mission: m.mission,
    fullGame: m.fullGame,
    lesson: m.lesson,
    level,
    side: s,
    shared: !room || m.shares.length === 2,
    share: m.shares.includes(s),
    rematch: m.votes.includes(s),
  }
}
export function roomInfo(r: Room, o: string, online: (owner: string) => boolean): RoomInfo {
  const side = seat(r, o)
  const seats = Object.fromEntries(
    sides
      .filter((s) => r.seats[s])
      .map((s) => {
        const v = r.seats[s]!
        return [s, { name: v.name, account: v.account, ready: v.ready, online: online(v.owner) }]
      }),
  )
  return {
    id: r.id,
    title: r.title,
    format: r.format,
    private: r.private,
    side,
    seats,
    match: side ? r.match : undefined,
    deck: side ? r.seats[side]?.deck : undefined,
  }
}
export function lessonStep(m: Match, v: View) {
  if (!m.lesson || m.unguided || retiredChapter(m) || v.winner || v.decision !== v.side) return
  const steps = lessons[m.lesson].steps,
    pos = m.lessonPos ?? 0
  const cue = steps[pos]
  if (!cue || !!cue.title !== (m.seats[v.side].owner !== 'AI')) return
  const action = cue.pick(v)
  if (!action) return
  return {
    key: action.key,
    title: cue.title ?? '',
    text: cue.text ?? '',
    number: steps.slice(0, pos + 1).filter((step) => step.title).length,
    total: steps.filter((step) => step.title).length,
  }
}
export function snapshot(m: Match, s: Side, prev: Head, botError?: string): Snapshot {
  const f = prev.frame
  return {
    brief: brief(m, s),
    view: f[s],
    instruction: lessonStep(m, f[s]),
    independent:
      m.lesson && (m.unguided || retiredChapter(m) || (m.lessonPos ?? 0) >= lessons[m.lesson].steps.length),
    decklist: m.room ? undefined : m.seats[s].deck?.cards,
    undo: !m.winner && !m.rewind && prev.side === s && f.reversible,
    chat: m.chat,
    rewind: m.rewind && { ...m.rewind, point: scopedPoint(m.rewind.point, s) },
    botError,
  }
}
