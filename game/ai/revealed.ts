import { cards } from '../catalog.ts'
import { atCursor, coversEvents, eventByRef, eventCursor, eventsSince, type EventCursor } from '../engine/eventWindow.ts'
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
  cursor: EventCursor
  steals?: TurnSteals
  psi?: { id: string; limit: number; bid: number }[]
  contest?: { id: string; limit: number }
  access?: { index: number; retained: number }
  pick?: number
  declined?: number
}
// A multiaccess or a long encounter can push a payment or steal out
// of the public event window before the next run on the same turn.
type TurnSteals = { turn: number; active: Side; taken?: 'archives' | 'ordinary'; denied?: string[] }

function recordSteal(v: View, previous: TurnSteals | undefined, e: BoardEvent): TurnSteals | undefined {
  if (e.kind === 'turn') return
  if (e.kind === 'steal') {
    const taken = e.from === 'archives' && previous?.taken !== 'ordinary' ? 'archives' : 'ordinary'
    return { ...previous, turn: v.turn, active: v.active, taken }
  }
  if (e.kind === 'effect' && e.type === 'payment' && e.cause?.kind === 'card' &&
      cardHints[e.cause.id]?.denyCentralSteal)
    return { ...previous, turn: v.turn, active: v.active, denied: [...previous?.denied ?? [], e.cause.id] }
  return previous
}

export function turnSteals(v: View, m: Memory) {
  const known = knownCards(v, m)?.steals
  if (known) return known.turn === v.turn && known.active === v.active ? known : undefined
  // Older checkpoints and standalone menus may have only the transcript.
  return v.events?.reduce<TurnSteals | undefined>((prior, e) => recordSteal(v, prior, e), undefined)
}

const limit = 8
const startOrder = (id?: string) => cardHints[id ?? '']?.optionalStartDraw === 'afterOrder'

export function knownCards(v: View, m: Memory) {
  const known = m.revealed
  return known?.side === v.side && atCursor(v, known.cursor) ? known : undefined
}

// Advance only on this seat's transcript, including silent movements
// after its last caption. An unexplained change or missing window expires
// the prediction. Rewinding restores the cursor together with its cards.
export function observeCards(v: View, m: Memory) {
  const cursor = eventCursor(v)
  if ((cursor.eventCount ?? cursor.logCount) === undefined) { delete m.revealed; return }
  const old = m.revealed
  // Older saved memories have only a caption ordinal. Rebuild from
  // visible events when that checkpoint cannot establish continuity.
  const current = old?.side === v.side && old.cursor && coversEvents(v, old.cursor) ? old : undefined
  const pending = current ? eventsSince(v, current.cursor) : v.events ?? []
  const rival = v.side === 'corp' ? 'runner' : 'corp'
  let top = current?.top ?? []
  let size = current?.size
  let hand = current?.hand
  let handSize = current?.handSize
  let steals = current?.steals
  let psi = current?.psi, contest = current?.contest
  if (steals && (steals.turn !== v.turn || steals.active !== v.active)) steals = undefined
  let access = current?.access
  let bottom = cardHints[v.runSource?.id ?? m.runCard ?? '']?.bottomAccess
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
  const mayOrder = (index: number) => v.servers.some(s => s.root.some(f => f.rezzed && startOrder(f.id))) ||
    pending.some((e, i) => i >= index && (e.kind === 'return' ||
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
        // Older transfers were marked only for an adjacent reveal.
        // Never substitute another event for an expired explicit link.
        const reveal = e.revealEvent === undefined && e.eventId === undefined
          ? v.events?.[v.events.indexOf(e) - 1] : eventByRef(v, e.revealEvent)
        if (reveal?.kind === 'reveal' && reveal.ids?.length === 1) hold(reveal.ids[0])
      }
    } else if (e.kind === 'install' && e.zone === 'hand' && e.side === 'corp' &&
        !e.id && !e.source && !e.host && hand?.length && e.uid &&
        v.servers.some(s => s.ice.some(t => t.uid === e.uid))) {
      // The ice slot is public even when its title is not. Expire
      // every possible match without forgetting an agenda still in HQ.
      hand = hand.filter(id => cards[id]?.type !== 'ice')
      if (handSize !== undefined) handSize--
    } else if ('zone' in e && e.zone === 'hand' && (e.kind === 'trash' ||
        e.kind === 'play' || e.kind === 'install' || e.kind === 'remove')) lose(e.id)
    else if ((e.kind === 'transfer' && e.from === 'hand') || (e.kind === 'install' && !e.zone) ||
        e.kind === 'mulligan' || e.kind === 'discard' || (e.kind === 'shuffle' && e.from === 'hand') ||
        (e.kind === 'sabotage' && e.hq)) hand = handSize = undefined
  }
  function event(e: BoardEvent, index: number) {
    observeHand(e)
    if (v.side === 'runner') steals = recordSteal(v, steals, e)
    // A retained R&D access stops being a repeat after a visible
    // draw, mill or shuffle. Trust the order only on a continuous
    // transcript, never on an initial or clipped history.
    if (current && v.side === 'runner' && m.freshRD === false &&
        (e.kind === 'draw' && e.side === 'corp' && e.count > 0 ||
          e.kind === 'shuffle' && e.side === 'corp' || e.kind === 'sabotage' && e.rd > 0))
      m.freshRD = true
    // A filtered install menu may omit cards from this seat's private look.
    if (e.kind === 'look' && e.side === v.side && e.deck === 'corp') return look(e.ids.slice(0, limit))
    if (e.kind === 'order' && e.side === 'corp') return reset()
    if (v.side === 'runner' && (
      (e.kind === 'turn' && e.side === 'corp' && mayOrder(index)) ||
      (e.kind === 'play' && e.side === 'corp' && cardHints[e.id]?.rdTop === 'order') ||
      (e.kind === 'run' && e.action?.kind === 'subroutine' && cardHints[e.action.id]?.rdTop === 'order')
    )) return reset()
    // Keep the actual source even on a redirected run. Remote numbers
    // are never reused, and the transcript may expire before the next score.
    if (v.side === 'corp' && e.kind === 'steal' && e.from?.startsWith('remote') && !m.lostRooms?.includes(e.from))
      (m.lostRooms ??= []).push(e.from)
    if (e.kind === 'reveal' && e.from === 'deck' && e.ids?.length &&
        cardHints[e.source ?? '']?.rdTop && cards[e.ids[0]]?.side === 'corp') {
      // Start triggers resolve in the Corp's chosen order. A private
      // reorder after the reveal leaves no public movement or caption.
      if (v.side === 'runner' && assetTriggers.turnStart.includes(e.source!) && mayOrder(index)) return reset()
      look(e.ids.slice(0, limit))
      if (cardHints[e.source!]?.rdTop === 'trashOne') group = e.ids
      return
    }
    if (e.kind === 'run') {
      if (e.start || e.replacement) access = undefined
      if (e.start) bottom = cardHints[e.start.sourceId ?? '']?.bottomAccess
      if (cardHints[e.replacement?.source?.id ?? '']?.rdTop === 'order') return reset()
      const read = e.access
      // Only a normal, indexed breach walks R&D from the top. Accesses
      // from set-aside cards and a root upgrade don't establish an order.
      if (v.side !== 'runner' || !read?.total || read.from !== 'rd' || bottom) return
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

  pending.forEach((e, i) => {
    if (e.kind === 'psi') {
      // Learn only revealed choices whose legal range we observed.
      // A forced zero conveys no preference. Never read a sealed bid.
      if (contest?.id === e.id && contest.limit && e[rival] <= contest.limit)
        psi = [...(psi ?? []).slice(1 - limit), { ...contest, bid: e[rival] }]
      contest = undefined
    }
    event(e, i)
  })
  const bid = v.psiBid
  if (bid?.available)
    contest = { id: bid.id, limit: Math.min(bid.limit ?? 2, bid.available[rival]) }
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
      atCursor(v, current.cursor) && current.size === v.corp.deck) return
  // Advance even an emptied checkpoint. Reprocessing an old access
  // against a smaller pile can resurrect a card that was hosted or moved.
  m.revealed = { side: v.side, cursor, top: top.slice(0, v.corp.deck), size: v.corp.deck,
    hand: hand?.length ? hand : undefined, handSize: actual, access, pick, declined, steals,
    ...(psi && { psi }), ...(contest && { contest }) }
}

export function rememberCards(v: View, a: Action, m: Memory) {
  const rd = knownCards(v, m)
  if (!rd) return
  const hint = cardHints[v.focus?.id ?? '']
  if (a.mode === 'decline' && hint?.installFromTop) rd.declined = v.turn
  else if (a.deckPosition && a.id && cards[a.id].side === 'corp') {
    if (a.pickPurpose === 'order' || (hint?.rdTop === 'order' && v.pickProgress?.orderedPrints)) {
      const rest = v.actions.filter(t => t.deckPosition && t.key !== a.key)
      if (rest.length > 1) return
      rd.top = [...(v.pickProgress?.orderedPrints ?? []), a.id, ...rest.map(t => t.id!)].slice(0, limit)
      delete rd.declined
    } else rd.pick = a.deckPosition - 1
  }
}
