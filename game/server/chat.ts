import type { ChatLine } from '../protocol.ts'
import type { Match, Room } from './model.ts'

export type ChatMessage = Omit<ChatLine, 'mine'> & { owner: string }

export function chatLines(table: Room | Match, owner: string): ChatLine[] {
  return (table.messages ?? []).map(line => ({
    n: line.n, at: line.at, text: line.text, name: line.name, side: line.side,
    mine: line.owner === owner || undefined,
  }))
}

export function spectatorChatEnabled(table: Match) {
  return table.spectators === true && table.allowSpectatorChat !== false
}
