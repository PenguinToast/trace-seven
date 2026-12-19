/** Private oracle tape. Never expose a matched queue to a seat or tensor. */
import type { Piece } from '../../engine/api.ts'

export const listenerTape = Symbol('private listener tape')

type Entry = { card: Piece; trigger: string; intrinsic?: true }
const events = new Set([
  'advance', 'agendaOpCredit', 'badPub', 'beforeScore', 'beforeTrace', 'derez',
  'discard', 'forfeit', 'moveGrid', 'powerAdded', 'spendInstalled', 'spendOutside',
  'unblanked', 'usedHardware', 'wouldEndRun',
  'replaceBreach',
  'action', 'play', 'played', 'trash',
  'break', 'fullBreak', 'iceBreakClick', 'fire',
  'approachIce', 'approachServer', 'encounterEnd',
  'turnStart', 'turnEnd', 'beforeApproach', 'beforeDraw', 'beforeEncounter', 'bypass', 'runEnd', 'runStart', 'passIce',
  'access', 'accessCount', 'accessTrash', 'archivesFlipped', 'beforeArchivesAccess',
  'install', 'rez', 'steal', 'score', 'breach', 'success', 'actionEnd', 'purge', 'damage', 'tag', 'removeTag', 'encounter',
])

export type PreventionCounts = {
  windows: number
  eligible: Record<string, number>
  invoked: Record<string, number>
}

// Count registrations, not games or repeated occurrences. Keep unobserved
// effects distinct from families that the private tape cannot inspect yet.
export function registrationCoverage(on: Record<string, string[]>,
  counts: Record<string, { matched: number, fired: number }>, prevention?: PreventionCounts) {
  const registered = new Set<string>(), tracked = new Set<string>()
  const untracked: Record<string, number> = {}
  for (const [event, ids] of Object.entries(on)) {
    const observable = events.has(event) || event === 'beforeDamage'
    if (!observable) untracked[event] = ids.length
    for (const id of ids) {
      const key = event + ':' + id
      if (registered.has(key)) throw Error('Duplicate listener ' + key)
      registered.add(key)
      if (observable) tracked.add(key)
    }
  }
  for (const key of Object.keys(counts)) {
    if (!tracked.has(key) || key.startsWith('beforeDamage:')) throw Error('Unexpected audited listener ' + key)
    if (counts[key].fired > counts[key].matched) throw Error('Unmatched firing ' + key)
  }
  // A paid interrupt can be invoked more than once per initial snapshot.
  // Count print coverage across both mechanisms without pooling their rates.
  if (prevention) for (const key of [...Object.keys(prevention.eligible), ...Object.keys(prevention.invoked)]) {
    if (!tracked.has(key) || !key.startsWith('beforeDamage:')) throw Error('Unexpected prevention source ' + key)
  }
  const missing = (field: 'matched' | 'fired') => [...tracked].filter(k => k.startsWith('beforeDamage:')
    ? !prevention?.[field === 'matched' ? 'eligible' : 'invoked'][k] : !counts[k]?.[field]).sort()
  const unmatched = missing('matched'), unfired = missing('fired')
  return { total: registered.size, audited: tracked.size, matched: tracked.size - unmatched.length,
    fired: tracked.size - unfired.length, unmatched, unfired, untracked }
}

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

  // Match.preventDamage snapshots eligible interrupts in active-player
  // order. The alternating priority loop can revisit a source after a pass.
  prevention(sources: Iterable<Piece>) {
    let started = false
    for (const p of sources) {
      if (!started) this.records.push('prevention')
      started = true
      this.records.push('beforeDamage:' + p.id)
    }
  }

  interrupt(p: Piece) {
    this.records.push('interrupt:beforeDamage:' + p.id)
  }

  drain() {
    return this.records.splice(0)
  }
}

// Instrument the real matching and resolution sites in the loaded module.
// Require both markers on the actual loaded objects, including Match.
export function instrument(source: string, module: 'reactions' | 'match' = 'reactions') {
  let code = source.replaceAll('\r\n', '\n')
  function after(anchor: string, extra: string) {
    if (code.split(anchor).length !== 2) throw Error('Expected one reaction anchor: ' + anchor)
    code = code.replace(anchor, () => anchor + '\n  ' + extra)
  }
  if (module === 'match') {
    after('const pending = new Map(this.activeCards().filter(p => this.canPreventDamage(p)).map(p => [p, p.marks]))',
      'this[listenerTape]?.prevention(pending.keys())')
    after('const prevent = abilityFlow({ g: this, side: state.side, source }, () => def(p).on!.beforeDamage(this, p))',
      'this[listenerTape]?.interrupt(p)')
  } else {
    after('queue: matchReactions(g, window, delayed), changed: false,\n  }',
      'g[listenerTape]?.match(matched.queue)')
    after('const effect = matchedEffect(entry)\n  const { g, event, list, ordered, turnOrder } = reactions',
      'g[listenerTape]?.fire(entry)')
  }
  const owner = module === 'match' ? 'Match' : 'resolveReactions'
  return "import { listenerTape } from '../bench/rust/listener_trace.ts'\n" + code +
    '\nObject.defineProperty(' + owner + ', listenerTape, { value: true })\n'
}
