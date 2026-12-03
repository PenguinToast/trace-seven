import { rival, type ChatLine, type Lobby } from '../../protocol.ts'
import type { Side } from '../../types.ts'

export type MultiplayerAlert = 'join' | 'ready' | 'chat'

// Coalesce bursts of the same cue. A join followed immediately by Ready
// still plays both, and repeated toggles cannot extend the cooldown.
export function alertLimiter() {
  const last = { join: -Infinity, ready: -Infinity, chat: -Infinity }
  return (signal: MultiplayerAlert, now: number) => {
    if (now - last[signal] < 1200) return false
    last[signal] = now
    return true
  }
}

// One update can contain several messages, including an echo of our own.
// Conversation numbers keep increasing when the history fills up.
export function incomingChat(before: ChatLine[] | undefined, after: ChatLine[] | undefined, side: Side) {
  const last = before?.at(-1)?.n ?? 0
  return after?.some(line => line.n > last && line.side !== side)
}

type Listening = { user: string | null; lobbySession: number; lobby: Lobby; target?: string }

// Keep the last known seats through a reconnect. New public listings and
// directory chat are history on a fresh socket, even if a table just opened.
export function lobbyAlert(before: Listening, after: Listening): MultiplayerAlert | undefined {
  const { user, lobbySession, lobby, target } = after
  if (!user || before.user !== user || !before.lobbySession || !lobbySession || before.target !== target) return
  const directory = !target && before.lobbySession === lobbySession
  const old = new Map(before.lobby.rooms.map(room => [room.id, room]))
  let notice: MultiplayerAlert | undefined
  for (const room of lobby.rooms) {
    if (target && room.id !== target) continue
    const prev = old.get(room.id)
    const { side, seats } = room
    if (!side) {
      if (directory && !prev && !room.private && !room.match && (!seats.corp || !seats.runner)) notice ??= 'join'
      continue
    }
    if (prev?.side !== side || prev.match) continue
    const other = rival(side)
    const them = seats[other]
    if (!them) continue
    const then = prev.seats[other]
    // The update that starts the match can also be the first ready signal.
    if (them.ready && !then?.ready) return 'ready'
    if (!then || (room.chatId && room.chatId !== prev.chatId)) notice = 'join'
    else if (incomingChat(prev.chat, room.chat, side)) notice ??= 'chat'
  }
  if (notice || !directory || !before.lobby.chat) return notice
  const last = before.lobby.chat.at(-1)?.n ?? 0
  if (lobby.chat?.some(line => !line.mine && line.n > last)) return 'chat'
}
