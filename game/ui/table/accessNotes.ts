import { cards } from '../../catalog.ts'
import { cardMention, joinMessages, msg, type Message } from '../../engine/messages.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import type { View } from '../../types.ts'

function clauses(m: Message) {
  return m.key === '@join' && m.args ? Object.values(m.args).filter(v => typeof v === 'object') : [m]
}

// A replay can show the notes without the original offers. Only remove
// a note if the current controls explain it, and keep other cards' taxes.
export function accessNotes(v: View, hint?: Message) {
  const face = v.focus
  if (!face?.id || !v.actions.some(a => a.access)) return
  const blocked = v.unavailable?.[face.uid]?.filter(a => a.access) ?? []
  if (!hint) return { blocked, hint }
  const card = cards[face.id]
  const reasons = blocked.flatMap(a => clauses(a.reason))
  const original = clauses(hint)
  const notes = original.filter(note => {
    if (reasons.some(reason => sameJSON(reason, note))) return false
    if (note.key !== '{0} · To {1}, put {2} on the bottom of your stack.' || !note.args) return true
    const { 0: source, 1: verb, 2: amount } = note.args
    if (typeof source !== 'object' || source.key !== '@card' || !cardMention(source, card) ||
        typeof verb !== 'object' || typeof amount !== 'object' || amount.key !== '{0} random cards from your grip' ||
        typeof amount.args?.[0] !== 'number') return true
    const price = msg('return {0} random cards', amount.args[0])
    const prices = [...v.actions.filter(a => a.access === verb.key).map(a => a.pickVerbMessage ?? a.labelMessage),
      ...blocked.filter(a => a.access === verb.key).map(a => a.terms.cost)]
    return !prices.length || prices.some(p => !p || !clauses(p).some(c => sameJSON(c, price)))
  })
  if (notes.length === original.length) return { blocked, hint }
  return { blocked, hint: notes.length ? joinMessages(notes, ' ') : undefined }
}
