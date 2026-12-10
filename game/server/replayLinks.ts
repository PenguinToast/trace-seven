import { timingSafeEqual } from 'node:crypto'
import { replaySignIn, sides, type ReplayLink } from '../protocol.ts'
import type { Side } from '../types.ts'
import { id, isSolo, sharedReplay, type Match } from './model.ts'
import { check, identifier, type Fields } from './validation.ts'

// Opponents may exchange private views without consenting to publish them.
// A solo player may also publish other views their recording makes available.
function permitted(m: Match, side: Side, perspective: ReplayLink['perspective']) {
  return perspective === side || (isSolo(m) && sharedReplay(m))
}

export function replayLink(m: Match, side: Side, branch: unknown) {
  check(m.winner, 'Complete the match first')
  check(branch === m.branch, 'The match was rewound. Reopen the result.')
  const link = m.replayLinks?.branch === branch ? m.replayLinks[side] : undefined
  // Existing retry receipts hash the grant in its original wire order.
  return link ? { key: link.key, perspective: link.perspective, guests: link.guests } : null
}

export const linkChanged = 'The replay link changed. Reopen sharing to see the current link.'

export function setReplayLink(m: Match, side: Side, p: Fields) {
  const current = replayLink(m, side, p.branch)
  // Compare under the match row lock. A stale dialog must never widen access
  // to a replacement link or silently reinstate a revoked one.
  check(p.key === (current?.key ?? null), linkChanged)
  if (p.revoke === true) {
    check(current, linkChanged)
    delete m.replayLinks![side]
    return null
  }
  check(!m.rewind, 'Resolve the pending rewind first')
  const { perspective, guests } = p
  check(p.revoke === undefined && typeof guests === 'boolean')
  check(perspective === 'corp' || perspective === 'runner' || perspective === 'omni')
  check(permitted(m, side, perspective), 'You can only link your own view of this match.')
  if (current?.guests === guests && current.perspective === perspective) return current
  if (m.replayLinks?.branch !== m.branch) m.replayLinks = { branch: m.branch }
  const link = { key: id(), perspective, guests } satisfies ReplayLink
  m.replayLinks[side] = link
  if (m.room) m.replayRevealed = true
  return link
}

// Only the stored grant chooses the view. Never infer broader rights from
// the recipient's seat, an unrelated watch link, or the supplied URL.
export function linkedPerspective(m: Match, key: unknown, user: string | null) {
  const unavailable = 'This replay link is unavailable.'
  const links = m.replayLinks
  check(m.winner && links?.branch === m.branch && identifier(key), unavailable)
  const side = sides.find(s => {
    const link = links[s]
    return link && key.length === link.key.length && timingSafeEqual(Buffer.from(key), Buffer.from(link.key))
  })
  check(side, unavailable)
  const link = links[side]!
  check(permitted(m, side, link.perspective), unavailable)
  check(link.guests || user, replaySignIn)
  return { side, perspective: link.perspective }
}
