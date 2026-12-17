import { cards, cardReference } from '../catalog.ts'
import { namedCard } from '../engine/logMessages.ts'
import type { Message } from '../engine/messages.ts'
import { assetTriggers, cardHints } from '../registry.ts'
import type { Action, BoardEvent, Side, View } from '../types.ts'
import type { Memory } from './memory.ts'

// Empty strings are unseen positions in a filtered menu. Never keep
// physical handles, or treat a search of the whole pile as an ordered look.
export type RevealedCards = {
  side: Side
  top: string[]
  size: number
  // Distinct prints in the opposing hand, without order or copy IDs.
  hand?: string[]
  handSize: number
  at: number
  offset: number
  access?: { index: number; retained: number }
  pick?: number
  declined?: number
}
const limit = 8
const startOrder = (id?: string) => cardHints[id ?? '']?.optionalStartDraw === 'afterOrder'
type Part = Message | string | number | undefined
const message = (p: Part) => typeof p === 'object' ? p : undefined
function print(p: Part) {
  const m = message(p)
  if (m?.key === '@card') return cardReference(m)?.id ?? namedCard(String(m.args?.[0]))?.id
}

// A filtered install menu omits operations. The private look that
// preceded it names all three in order. Other people never get that line.
function privateLook(m: Message) {
  if (m.key !== '@join') return
  const head = message(m.args?.[0])
  const explicit = head?.key === 'R&D' || head?.key === 'Top card' ||
    (head?.key === 'Top of {server}' && message(head.args?.server)?.key === 'R&D')
  if (!explicit) {
    const source = cardHints[print(head) ?? '']
    if (!source?.installFromTop && source?.rdTop !== 'look') return
  }
  const tail = message(m.args?.[1])
  const list = tail?.key === '@join' ? tail : m
  const ids: string[] = []
  for (let i = list === m ? 1 : 0; list.args?.[i] && ids.length < limit; i++) {
    const id = print(list.args[i])
    if (!id || cards[id].side !== 'corp') return
    ids.push(id)
  }
  return ids.length ? ids : undefined
}

function offset(v: View) {
  const last = v.events?.at(-1)
  return last?.at === v.logCount ? last?.offset ?? 0 : 0
}

// Advance only on this seat's transcript, including silent movements
// after its last caption. An unexplained change or missing window expires
// the prediction. Rewinding restores the cursor together with its cards.
export function observeCards(v: View, m: Memory) {
  const end = v.logCount
  if (end === undefined) { delete m.revealed; return }
  const start = end - v.log.length
  const old = m.revealed
  const current = old?.side === v.side && old.at >= start && old.at <= end &&
    (old.at !== end || old.offset <= offset(v)) ? old : undefined
  const rival = v.side === 'corp' ? 'runner' : 'corp'
  let top = current?.top ?? []
  let size = current?.size
  let hand = current?.hand
  let handSize = current?.handSize
  let access = current?.access
  let pick = current?.pick
  let declined = current?.declined
  let group: readonly string[] | undefined
  function reset(ids: string[] = []) {
    top = ids
    pick = access = declined = undefined
    group = undefined
    size = undefined
  }
  function look(ids: string[]) {
    // A second, shorter look need not erase the deeper positions.
    const match = ids.every((id, i) => !top[i] || top[i] === id)
    reset(match ? ids.concat(top.slice(ids.length)) : ids)
  }
  // The Runner may get no menu between the mandatory draw and the
  // Corp installing over the asset. Include cards that left play.
  const mayOrder = (at: number) => v.servers.some(s => s.root.some(f => f.rezzed && startOrder(f.id))) ||
    v.events?.some(e => e.at >= at && (e.kind === 'return' ||
      ((e.kind === 'trash' || e.kind === 'remove') && e.zone === 'installed')) && startOrder(e.id))
  function remove(pos: number, n: number) {
    if (size !== undefined) size -= n
    if (top.length) top = top.slice(0, pos).concat(top.slice(pos + n))
    if (access) access = { ...access, retained: Math.max(pos, access.retained - n) }
    pick = declined = undefined
    group = undefined
  }
  function hold(id?: string) {
    if (!id || cards[id]?.side !== rival || hand?.includes(id)) return
    hand = [...(hand ?? []).slice(1 - limit), id]
  }
  function lose(id?: string) {
    if (handSize !== undefined) handSize--
    if (!id) hand = undefined
    else if (hand?.includes(id)) hand = hand.filter(t => t !== id)
  }
  function observeHand(e: BoardEvent) {
    if (e.kind === 'reveal' && e.from === 'hand') e.ids?.forEach(hold)
    if (e.kind === 'run' && rival === 'corp' && e.access?.from === 'hq' &&
        cards[e.access.id]?.type !== 'upgrade') hold(e.access.id)
    if (e.kind === 'steal' && rival === 'corp' && e.from === 'hq') lose(e.id)
    if (e.kind === 'damage' && rival === 'runner') e.lost.forEach(t => lose(t.id))
    if (!('side' in e) || e.side !== rival) return
    if (e.kind === 'draw') {
      if (handSize !== undefined) handSize += e.count
      if (rival === 'corp') top.slice(0, e.count).forEach(hold)
    } else if (e.kind === 'return' && e.destination === 'hand') {
      if (handSize !== undefined) handSize++
      hold(e.id)
    } else if (e.kind === 'recover' || (e.kind === 'transfer' && e.destination === 'hand')) {
      if (handSize !== undefined) handSize++
      if (e.kind === 'transfer' && e.revealed) {
        const at = e.revealAt ?? e.at
        const reveal = v.events?.findLast(t => t.at === at && t.kind === 'reveal')
        if (reveal?.kind === 'reveal' && reveal.ids?.length === 1) hold(reveal.ids[0])
      }
    } else if ('zone' in e && e.zone === 'hand' && (e.kind === 'trash' ||
        e.kind === 'play' || e.kind === 'install' || e.kind === 'remove')) lose(e.id)
    else if ((e.kind === 'transfer' && e.from === 'hand') || (e.kind === 'install' && !e.zone) ||
        e.kind === 'mulligan' || e.kind === 'discard' || (e.kind === 'shuffle' && e.from === 'hand') ||
        (e.kind === 'sabotage' && e.hq)) hand = handSize = undefined
  }
  function event(e: BoardEvent) {
    observeHand(e)
    // Keep the actual source even on a redirected run. Remote numbers
    // are never reused, and the transcript may expire before the next score.
    if (v.side === 'corp' && e.kind === 'steal' && e.from?.startsWith('remote') && !m.lostRooms?.includes(e.from))
      (m.lostRooms ??= []).push(e.from)
    if (e.kind === 'reveal' && e.from === 'deck' && e.ids?.length &&
        cardHints[e.source ?? '']?.rdTop && cards[e.ids[0]]?.side === 'corp') {
      // Start triggers resolve in the Corp's chosen order. A private
      // reorder after the reveal leaves no public movement or caption.
      if (v.side === 'runner' && assetTriggers.turnStart.includes(e.source!) && mayOrder(e.at)) return reset()
      look(e.ids.slice(0, limit))
      if (cardHints[e.source!]?.rdTop === 'trashOne') group = e.ids
      return
    }
    if (e.kind === 'run') {
      if (e.start || e.replacement) access = undefined
      if (cardHints[e.replacement?.source?.id ?? '']?.rdTop === 'order') return reset()
      const read = e.access
      // Only a normal, indexed breach walks R&D from the top. Accesses
      // from set-aside cards and a root upgrade don't establish an order.
      if (v.side !== 'runner' || !read?.total || read.from !== 'rd') return
      if (read.index === 1) access = { index: 0, retained: 0 }
      if (!access || read.index !== access.index + 1 || access.retained >= limit) return
      if (cards[read.id]?.type === 'upgrade') {
        // The ordinal includes root cards. Only the current access menu
        // can distinguish a root that may have left before the next read.
        if (read.index !== v.accessing?.index || read.id !== v.focus?.id || v.phase !== 'access') {
          access = undefined
          return
        }
        if (v.servers.some(s => s.id === 'rd' && s.root.some(f => f.uid === v.focus!.uid))) {
          access = { ...access, index: read.index }
          return
        }
      }
      const pos = access.retained
      if (top[pos] && top[pos] !== read.id) top = top.slice(0, pos)
      top = [...top]
      top[pos] = read.id
      access = { index: read.index, retained: pos + 1 }
      return
    }
    if (!top.length && !access && e.kind !== 'draw') return
    if ((e.kind === 'steal' && e.from === 'rd') ||
        (e.kind === 'trash' && e.side === 'corp' && e.zone === 'deck') ||
        (e.kind === 'install' && e.side === 'corp' && e.zone === 'deck')) {
      const pos = pick ?? (access ? access.retained - 1 : undefined)
      if (pos !== undefined && pos >= 0 && e.id && e.id === top[pos]) return remove(pos, 1)
      // The other seat may know the revealed group but not which of
      // two identical copies left it. Never guess a slot from a handle.
      if (e.id && group?.includes(e.id) && group.indexOf(e.id) === group.lastIndexOf(e.id))
        return remove(group.indexOf(e.id), 1)
      return reset()
    }
    if (!('side' in e) || e.side !== 'corp') return
    if (e.kind === 'draw' || (e.kind === 'sabotage' && e.rd)) {
      remove(0, e.kind === 'draw' ? e.count : e.rd)
      access = undefined
    } else if (e.kind === 'shuffle' || e.kind === 'mulligan' ||
        (e.kind === 'transfer' && (e.from === 'deck' || e.destination === 'deck')) ||
        (e.kind === 'return' && e.destination === 'deck') ||
        (e.kind === 'aside' && e.from === 'deck') || (e.kind === 'remove' && e.zone === 'deck'))
      reset()
  }

  const since = current?.at ?? start
  const events = v.events ?? []
  let j = events.length
  while (j && events[j - 1].at >= since) j--
  for (let at = since; at <= end; at++) {
    const line = at > since ? v.logMessages?.[at - start - 1] : undefined
    if (line) {
      const ids = privateLook(line.message)
      if (ids) look(ids)
      // Moving within a pile or privately ordering it need not change
      // its size. Forget the order at a possible opposing reorder.
      else if (top.length) {
        const caption = message(line.message.args?.[0]) ?? line.message
        const key = caption.key
        if (key.includes('puts {card}') && key.includes('{server}')) reset()
        if (v.side === 'runner' && (line.turn && line.side === 'corp' && mayOrder(at) ||
            key === 'Corp rezzes {card} for {credits}' && startOrder(print(caption.args?.card)) ||
            line.kind === 'ice' && cardHints[print(line.message.args?.[0]) ?? '']?.rdTop === 'order')) reset()
      }
    }
    while (j < events.length && events[j].at === at) {
      const e = events[j++]
      if (at > since || (e.offset ?? 0) > (current?.offset ?? 0)) event(e)
    }
  }
  if (size !== undefined && size !== v.corp.deck) {
    reset()
    if (rival === 'corp') hand = undefined
  }
  const actual = v[rival].hand.length
  if ((handSize !== undefined && handSize !== actual) || (hand && hand.length > actual)) hand = undefined
  if (v.phase === 'choice') {
    // In a partial reorder the selected cards are already the fixed
    // prefix. The remaining options carry their updated positions.
    const ordered = v.pickProgress?.orderedPrints
    if (ordered?.length && cardHints[v.focus?.id ?? '']?.optionalStartDraw === 'afterOrder')
      top = ordered.slice(0, limit)
    for (const a of v.actions) {
      if (!a.deckPosition || a.deckPosition > limit || cards[a.id!]?.side !== 'corp') continue
      if (top[a.deckPosition - 1] === a.id) continue
      top = top.slice()
      while (top.length < a.deckPosition) top.push('')
      top[a.deckPosition - 1] = a.id!
    }
  }
  if (!v.run) access = undefined
  if (v.phase === 'action') pick = undefined
  // Keep the checkpoint shareable through unrelated decisions.
  if (current && top === current.top && access === current.access && pick === current.pick &&
      hand === current.hand && actual === current.handSize &&
      current.at > end - 8 && current.size === v.corp.deck) return
  // Advance even an emptied checkpoint. Reprocessing an old access
  // against a smaller pile can resurrect a card that was hosted or moved.
  m.revealed = { side: v.side, at: end, offset: offset(v), top: top.slice(0, v.corp.deck), size: v.corp.deck,
    hand: hand?.length ? hand : undefined, handSize: actual, access, pick, declined }
}

export function rememberCards(v: View, a: Action, m: Memory) {
  const rd = m.revealed
  if (!rd || v.logCount === undefined) return
  const hint = cardHints[v.focus?.id ?? '']
  if (a.mode === 'decline' && hint?.installFromTop) rd.declined = v.turn
  else if (a.deckPosition && a.id && cards[a.id].side === 'corp') {
    if (a.pickPurpose === 'order' || (hint?.rdTop === 'order' && v.pickProgress?.orderedPrints)) {
      const rest = v.actions.filter(t => t.deckPosition && t.key !== a.key)
      if (rest.length > 1) return
      rd.top = [...(v.pickProgress?.orderedPrints ?? []), a.id, ...rest.map(t => t.id!)].slice(0, limit)
      delete rd.declined
    } else rd.pick = a.deckPosition - 1
  } else return
  rd.at = v.logCount
  rd.offset = offset(v)
}
