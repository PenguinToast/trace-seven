import type { Client } from 'pg'
import { splitGroups } from '../engine/actionTerms.ts'
import { cardAlias, cardName, joinMessages, msg, recordedMessage, type Message } from '../engine/messages.ts'
import { moveMessage, readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { readStored } from './boardStorage.ts'
import { cards } from '../catalog.ts'
import type { MovePlan, View } from '../types.ts'

// Retain only the private detail that the public move omits.
export function extraCaption(playback: PlaybackMove, view: View, key: string, { breakPlan, passOnApproach, trashInstalled, reverseGroups }: MovePlan) {
  if (playback.kind === 'preference') {
    if (key === 'review-programs') return msg('Review next program install')
    if (key === 'windows') return msg('Change priority stops')
    if (key === 'funding') return msg('Change credit sources')
    if (key === 'hold') return msg('Change next priority stop')
    return msg('Change window preference')
  }
  if (passOnApproach) return msg('Pass if unchanged')
  // A selected custom interface can cost both credits and the breaker
  // itself. The ordinary playback cost records only the numeric part.
  if (playback.kind === 'break' && breakPlan)
    return view.actions.find(a => a.key === key)?.breakQuote?.otherCostMessage
  if (playback.kind === 'choice' && view.splitEffects && view.splitGroupA === undefined) {
    const mask = view.actions.find(a => a.key === key)?.splitMask
    if (mask !== undefined) return joinMessages(splitGroups(view.splitEffects, reverseGroups ? ~mask : mask))
  }
  if (playback.kind !== 'install' || !trashInstalled) return
  const install = view.actions.find(a => a.key === key)?.serverInstall
  if (!install) return
  const { server, zone } = install
  const site = view.servers.find(s => s.id === server)!
  const removed = site[zone].flatMap((f, i) => {
    const title = f.title ?? cards[f.id ?? '']?.title
    return trashInstalled.includes(f.uid) ? [msg('#{0} {1}', i + 1, f.id && cards[f.id] ? cardName(cards[f.id]) : title ? cardAlias(title) : msg('card'))] : []
  })
  return removed.length ? msg('Trash {0}', joinMessages(removed, ', ')) : msg(zone === 'ice' ? 'Keep all ice' : 'Keep all root cards')
}

export function decisionCaption(playback: PlaybackMove, detail?: Message): Message {
  if (!detail || playback.kind === 'private') return moveMessage(playback)
  if (playback.kind === 'preference') return detail
  const move = playback.kind === 'install' ? { ...playback, removed: undefined }
    : playback.kind === 'break' ? { ...playback, credits: undefined } : playback
  return joinMessages([moveMessage(move), detail])
}

// The rewind index keeps the tagged message after the frame is discarded.
// The caller holds the match lock. Never copy captions for pinned frames.
export async function preserveDecisionCaptions(db: Client, id: string, after: number) {
  for (;;) {
    const { rows } = await db.query<{ rev: number; frame: Buffer }>(`
      SELECT s.rev,s.frame FROM steps s JOIN decisions d USING(id,rev)
      WHERE s.id=$1 AND s.rev>$2 AND s.reported IS NOT TRUE AND d.label IS NULL AND octet_length(s.frame)>0
      ORDER BY s.rev LIMIT 128`, [id, after])
    const captions = rows.map(({ rev, frame }) => {
      const saved = readStored(frame)
      return { rev, label: 'message:' + JSON.stringify(decisionCaption(readPlaybackMove(saved.playback), saved.caption && recordedMessage(saved.caption))) }
    })
    if (captions.length) await db.query(`
      UPDATE decisions d SET label=c.label FROM unnest($2::int[], $3::text[]) AS c(rev,label)
      WHERE d.id=$1 AND d.rev=c.rev AND d.label IS NULL`,
      [id, captions.map(c => c.rev), captions.map(c => c.label)])
    if (rows.length < 128) break
    after = rows.at(-1)!.rev
  }
}
