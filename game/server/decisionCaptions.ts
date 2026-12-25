import { splitGroups } from '../engine/actionTerms.ts'
import { cardAlias, cardName, joinMessages, msg } from '../engine/messages.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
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
