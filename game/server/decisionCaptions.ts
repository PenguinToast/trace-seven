import type { Client } from 'pg'
import { english, joinMessages, msg, validMessageData, type Message } from '../engine/messages.ts'
import { moveMessage, type PlaybackMove } from '../engine/playbackMove.ts'
import { isStored, readStored } from './boardStorage.ts'
type Details = {
  labelMessage?: Message
  input: { passOnApproach?: true; trashInstalled?: string[]; trashIce?: string[] }
}

// The public move already describes the play. Only retain a private qualifier
// when it records something deliberately left out of that representation.
export function extraCaption(playback: PlaybackMove, move?: Details): Message | undefined {
  if (!move || playback.kind === 'legacy' || playback.kind === 'private') return
  if (playback.kind === 'preference') return move.labelMessage
  if (move.input.passOnApproach) return msg('Pass if unchanged')
  if (playback.kind === 'install' && (move.input.trashInstalled || move.input.trashIce)) {
    // The second part records the original slots or an explicit keep-all.
    const plan = move.labelMessage?.key === '@join' && move.labelMessage.args?.[1]
    if (validMessageData(plan)) return plan
  }
}

export function decisionCaption(playback: PlaybackMove, detail?: Message): Message {
  if (!detail || playback.kind === 'private' || playback.kind === 'legacy') return moveMessage(playback)
  if (playback.kind === 'preference') return detail
  const move = playback.kind === 'install' ? { ...playback, removed: undefined } : playback
  return joinMessages([moveMessage(move), detail])
}

// The rewind index outlives a discarded frame. A tagged message in its
// existing text column distinguishes new captions from plain legacy labels.
const prefix = 'message:'
export function prunedCaption(label: string): Message | undefined {
  if (!label.startsWith(prefix)) return
  try {
    const message = JSON.parse(label.slice(prefix.length))
    if (validMessageData(message)) return message
  } catch { /* An older literal label can have the same prefix. */ }
}

// Both callers hold the match lock. Do not copy captions for pinned frames,
// or inflate an entire abandoned match at once on a long rewind.
export async function preserveDecisionCaptions(db: Client, id: string, afterOrRevisions: number | number[]) {
  const range = typeof afterOrRevisions === 'number' ? 's.rev > $2' : 's.rev = ANY($2::int[])'
  let after = -1
  for (;;) {
    const { rows }: { rows: { rev: number; key: string | null; frame: Buffer | null }[] } = await db.query(`
      SELECT s.rev,s.key,CASE WHEN s.key IS NULL THEN s.frame END AS frame
      FROM steps s JOIN decisions d USING(id,rev)
      WHERE s.id=$1 AND ${range} AND s.rev>$3 AND s.reported IS NOT TRUE AND d.label IS NULL
        AND (s.key IS NOT NULL OR octet_length(s.frame)>0)
      ORDER BY s.rev LIMIT 128`, [id, afterOrRevisions, after])
    const captions = rows.flatMap(({ rev, key, frame }) => {
      if (frame && isStored(frame)) {
        const saved = readStored(frame)
        return [{ rev, label: prefix + JSON.stringify(decisionCaption(saved.playback, saved.caption)) }]
      }
      if (!key) return []
      let move
      try { move = JSON.parse(key) } catch { return [] } // Retired input without an indexed caption.
      return validMessageData(move?.labelMessage) ? [{ rev, label: english(move.labelMessage) }] : []
    })
    if (captions.length) await db.query(`
      UPDATE decisions d SET label=c.label FROM unnest($2::int[], $3::text[]) AS c(rev,label)
      WHERE d.id=$1 AND d.rev=c.rev AND d.label IS NULL`,
      [id, captions.map(c => c.rev), captions.map(c => c.label)])
    if (rows.length < 128) break
    after = rows.at(-1)!.rev
  }
}
