import { rival, type ChatLine, type Lobby } from '../../protocol.ts'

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
export function incomingChat(before: ChatLine[] | undefined, after: ChatLine[] | undefined) {
  const last = before?.at(-1)?.n ?? 0
  return after?.some(line => line.n > last && !line.mine)
}

// A room ID, the directory (undefined), or another screen (null).
type Listening = { user: string | null; lobbySession: number; lobby: Lobby; target?: string | null }

// Keep the last known seats through a reconnect. New public listings and
// directory chat are history on a fresh socket, even if a table just opened.
export function multiplayerAlerts(before: Listening, after: Listening): { joins: string[]; sound?: MultiplayerAlert } {
  const { user, lobbySession, lobby, target } = after
  const joins: string[] = []
  if (!user || before.user !== user || !before.lobbySession || !lobbySession ||
      (before.lobby.rooms === lobby.rooms && before.lobby.chat === lobby.chat)) return { joins }
  const inLobby = target !== null && before.target === target
  const directory = inLobby && !target && before.lobbySession === lobbySession
  const old = new Map(before.lobby.rooms.map(room => [room.id, room]))
  let sound: MultiplayerAlert | undefined
  for (const room of lobby.rooms) {
    const prev = old.get(room.id)
    const { side, seats } = room
    if (!side) {
      if (directory && !prev && !room.private && !room.match && (!seats.corp || !seats.runner)) sound ??= 'join'
      continue
    }
    if (prev?.side !== side || prev.match) continue
    const other = rival(side)
    const them = seats[other]
    const then = prev.seats[other]
    if (them && (!then || (room.chatId && room.chatId !== prev.chatId))) {
      if (room.id !== target) joins.push(room.id)
      if (sound !== 'ready') sound = 'join'
    }
    if (!inLobby || (target && room.id !== target)) continue
    // The update that starts the match can also be the first ready signal.
    if (them?.ready && !then?.ready) sound = 'ready'
    else if (prev.chatId === room.chatId && incomingChat(prev.chat, room.chat)) sound ??= 'chat'
  }
  if (directory && before.lobby.chat && incomingChat(before.lobby.chat, lobby.chat)) sound ??= 'chat'
  return { joins, sound: joins.length ? 'join' : sound }
}
