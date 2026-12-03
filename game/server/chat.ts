import type { Client } from 'pg'
import type { ChatLine, LobbyChatLine } from '../protocol.ts'
import type { Side } from '../types.ts'
import { check, plain } from './validation.ts'

function chatText(value: unknown) {
  check(typeof value === 'string')
  const text = value.trim()
  check(text.length && plain(text, 500, true), 'Enter a message of 1 to 500 characters')
  return text
}

export function appendChat(lines: ChatLine[], side: Side, value: unknown) {
  const n = 1 + (lines.at(-1)?.n ?? 0)
  lines.push({ side, text: chatText(value), n })
  if (lines.length > 64) lines.shift()
  return n
}

// Serialize the directory's short history across replicas. Assign n in
// commit order, and cap bursts across all tabs of an account and all senders.
export async function postLobbyChat(db: Client, owner: string, value: unknown) {
  const text = chatText(value)
  await db.query("SELECT pg_advisory_xact_lock(hashtext('lobby-chat'), hashtext(current_schema()))")
  const { rows: [usage] } = await db.query(`
    SELECT count(*) < 32 AND count(*) FILTER (WHERE owner=$1) < 6 AS allowed
    FROM lobby_messages WHERE created_at > clock_timestamp() - interval '10 seconds'`, [owner])
  check(usage.allowed, 'Lobby chat is busy. Try again in a few seconds.')
  const { rows: [line] } = await db.query(`INSERT INTO lobby_messages(owner,text) VALUES ($1,$2)
    RETURNING n`, [owner, text])
  await db.query(`DELETE FROM lobby_messages WHERE n IN
    (SELECT n FROM lobby_messages ORDER BY n DESC OFFSET 32)`)
  return Number(line.n)
}

// Use current display names so a reclaimed name never attributes a recent
// message to another account. The account key stays on the server.
export async function readLobbyChat(db: Client) {
  const { rows } = await db.query<{ n: string; created_at: Date; owner: string; name: string; text: string }>(`
    SELECT m.n, m.created_at, m.owner, a.username AS name, m.text
    FROM lobby_messages m JOIN accounts a ON a.owner=m.owner
    WHERE m.created_at > now() - interval '24 hours' ORDER BY m.n DESC LIMIT 32`)
  rows.reverse()
  return (owner: string): LobbyChatLine[] => rows.map(line => ({
    n: Number(line.n), at: line.created_at.getTime(), name: line.name, text: line.text, mine: line.owner === owner || undefined,
  }))
}
