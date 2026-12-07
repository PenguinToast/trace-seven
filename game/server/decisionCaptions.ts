import type { Client } from 'pg'
import { english, validMessageData } from '../engine/messages.ts'

// Rewind and offline compaction discard the entire private move envelope.
// Only then does its caption need a separate home in the retained index.
// Both callers hold the match lock, and reported positions keep their moves.
export async function preserveDecisionCaptions(db: Client, id: string, afterOrRevisions: number | number[]) {
  const range = typeof afterOrRevisions === 'number' ? 's.rev > $2 AND octet_length(s.frame)>0' : 's.rev = ANY($2::int[])'
  const { rows } = await db.query<{ rev: number; key: string }>(`
    SELECT s.rev,s.key FROM steps s JOIN decisions d USING(id,rev)
    WHERE s.id=$1 AND ${range} AND s.reported IS NOT TRUE AND s.key IS NOT NULL AND d.label IS NULL`,
    [id, afterOrRevisions])
  const captions = rows.flatMap(({ rev, key }) => {
    let move
    try { move = JSON.parse(key) } catch { return [] } // Retired input without an indexed caption.
    return validMessageData(move?.labelMessage) ? [{ rev, label: english(move.labelMessage) }] : []
  })
  if (captions.length) await db.query(`
    UPDATE decisions d SET label=c.label FROM unnest($2::int[], $3::text[]) AS c(rev,label)
    WHERE d.id=$1 AND d.rev=c.rev AND d.label IS NULL`,
    [id, captions.map(c => c.rev), captions.map(c => c.label)])
}
