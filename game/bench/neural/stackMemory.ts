/** Offline, per-seat knowledge of the Runner's next draws. */
import { cards, cardReference } from '../../catalog.ts'
import { namedCard, type Message } from '../../engine/logMessages.ts'
import { eventOffset } from '../../engine/logWindow.ts'
import type { BoardEvent, Side, View } from '../../types.ts'

export type StackMemory = { side: Side; at: number; offset: number; size: number; top: string[] }

const part = (value?: Message | string | number) => typeof value === 'object' ? value : undefined
function print(m?: Message) {
  if (m?.key === '@card') return cardReference(m)?.id ?? namedCard(String(m.args?.[0]))?.id
}

// Q-Loop's private reveal event has no IDs. Its accompanying structured
// line names the cards in order, including duplicates. Other private looks
// can use the same caption. Never inspect rendered prose or copy handles.
function privateLook(m: Message) {
  const head = part(m.args?.[0]), list = part(m.args?.[1])
  if (m.key !== '@join' || !list) return
  const ids: string[] = []
  if (head?.key === 'Top of stack') {
    for (let i = 0; i < 8; i++) {
      const entry = list.key === '@join' ? part(list.args?.[i]) : i ? undefined : list
      if (!entry) break
      const id = print(entry)
      if (!id || cards[id]?.side !== 'runner') return
      ids.push(id)
    }
  } else if (print(head) === 'muslihat_multifarious_marketeer') {
    const id = print(list)
    if (id && cards[id]?.side === 'runner') ids.push(id)
  }
  if (ids.length) return ids
}

// A public reveal from the stack can also be the result of a search.
// Only these effects explicitly reveal an ordered prefix and leave it in
// place until a separate transfer, install or shuffle.
const reveals = new Set(['prognostic_q_loop', 'hyoubu_institute_absolute_clarity', 'loot_box'])

export function observeStack(v: View, previous?: StackMemory): StackMemory {
  if (v.corp.deckOrder || v.runner.deckOrder || !v.decklist) throw Error('Expected a seat projection')
  const end = v.logCount, offset = eventOffset(v) ?? 0
  const next: StackMemory = { side: v.side, at: end ?? -1, offset, size: v.runner.deck, top: [] }
  if (end === undefined || !v.logMessages || v.logMessages.length !== v.log.length) return next
  const start = end - v.log.length
  if (previous && (previous.side !== v.side || previous.at < start || previous.at > end ||
      (previous.at === end && previous.offset > offset))) return next
  let size = previous?.size, top = previous?.top ?? []
  function forget() {
    top = []
    size = undefined
  }
  function look(ids: readonly string[]) {
    top = ids.every((id, i) => !top[i] || top[i] === id) ? [...ids, ...top.slice(ids.length)] : [...ids]
  }
  function event(e: BoardEvent) {
    if (e.kind === 'reveal' && e.from === 'deck' && e.ids?.length && reveals.has(e.source ?? '') &&
        e.ids.every(id => cards[id]?.side === 'runner')) {
      look(e.ids)
      return
    }
    if (!('side' in e) || e.side !== 'runner') return
    if (e.kind === 'draw') {
      top = top.slice(e.count)
      if (size !== undefined) size -= e.count
    } else if (e.kind === 'mulligan' || e.kind === 'shuffle' || e.kind === 'aside' ||
        (e.kind === 'return' && e.destination === 'deck') ||
        (e.kind === 'transfer' && (e.from === 'deck' || e.destination === 'deck')) ||
        ((e.kind === 'install' || e.kind === 'trash' || e.kind === 'remove' || e.kind === 'play') &&
          (!e.zone || e.zone === 'deck'))) forget()
  }
  // Silent movements can follow the last line even if logCount hasn't
  // changed. Always advance the cursor, including when knowledge expires.
  const since = previous?.at ?? start, events = v.events ?? []
  let j = events.length
  while (j && events[j - 1].at >= since) j--
  for (let at = since; at <= end; at++) {
    if (at > since) {
      const m = v.logMessages[at - start - 1].message
      const ids = v.side === 'runner' && privateLook(m)
      if (ids) look(ids)
      // Moving a card within the stack can leave both its size and the
      // event stream unchanged, e.g. The Class Act's bottom placement.
      const caption = m.key === '@join' ? part(m.args?.[0]) : m
      if (caption?.key.startsWith('Runner puts ') && caption.key.endsWith('the stack')) forget()
    }
    while (j < events.length && events[j].at === at) {
      const e = events[j++]
      if (at > since || (e.offset ?? 0) > (previous?.offset ?? 0)) event(e)
    }
  }
  if ((size === undefined || size === next.size) && top.length <= next.size) next.top = top
  return next
}

// A hypothetical game begins with a separate transcript. Keep the root
// seat's disclosures only. Never replay the synthetic setup over them.
export function rebaseStack(v: View, prior: StackMemory): StackMemory {
  const next = observeStack(v)
  if (prior.side !== v.side || prior.size !== next.size || next.at < 0) throw Error('Incompatible stack')
  return { ...next, top: prior.top.slice() }
}
