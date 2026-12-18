/** Private oracle tape. Never expose a matched queue to a seat or tensor. */
import type { Piece } from '../../engine/api.ts'

export const listenerTape = Symbol('private listener tape')

type Entry = { card: Piece; trigger: string; intrinsic?: true }
const events = new Set(['runStart', 'passIce', 'install', 'rez', 'steal', 'score'])

function key({ card, trigger, intrinsic }: Entry) {
  if (intrinsic || !events.has(trigger)) return
  if (card.owner !== card.card.side) throw Error('Unexpected listener owner for ' + card.id)
  return trigger + ':' + card.id
}

export class ListenerTape {
  private records: string[] = []

  // Record each owner's queue in source order, before nested changes can
  // invalidate a listener. The active seat still resolves first in play.
  match(queue: Entry[]) {
    let started = false
    for (const side of ['corp', 'runner']) {
      for (const entry of queue) {
        if (entry.card.owner !== side) continue
        const name = key(entry)
        if (!name) continue
        if (!started) this.records.push('match')
        started = true
        this.records.push(name)
      }
    }
  }

  fire(entry: Entry) {
    const name = key(entry)
    if (name) this.records.push('fire:' + name)
  }

  drain() {
    return this.records.splice(0)
  }
}

// Instrument the real matching and resolution sites in the loaded module.
// The marker belongs to that exact resolveReactions function, not the CLI.
export function instrument(source: string) {
  let code = source.replaceAll('\r\n', '\n')
  function after(anchor: string, extra: string) {
    if (code.split(anchor).length !== 2) throw Error('Expected one reaction anchor: ' + anchor)
    code = code.replace(anchor, () => anchor + '\n  ' + extra)
  }
  after('queue: matchReactions(g, window, delayed), changed: false,\n  }',
    'g[listenerTape]?.match(matched.queue)')
  after('const effect = matchedEffect(entry)\n  const { g, event, list, ordered, turnOrder } = reactions',
    'g[listenerTape]?.fire(entry)')
  return "import { listenerTape } from '../bench/rust/listener_trace.ts'\n" + code +
    '\nObject.defineProperty(resolveReactions, listenerTape, { value: true })\n'
}
