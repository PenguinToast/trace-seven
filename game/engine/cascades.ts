import type { Cascade, CascadeEffect, CascadeRow, Side } from '../types.ts'
import type { Piece, Run, Subroutine } from './api.ts'
import { isVisible, type Viewer } from './projection.ts'
import type { EventRef } from './transcript.ts'
import { describeSub, EncounterRow, liveInstruction } from './encounterSubs.ts'

// A cascade may outlive its ice or an instruction that disappeared. Keep
// the rule as it fired, and render a fresh public description on projection.
export class LiveCascadeRow implements CascadeRow {
  instruction: Subroutine
  noEnd?: number
  status: CascadeRow['status']
  effects?: CascadeRow['effects']
  prevented?: CascadeRow['prevented']

  constructor(instruction: Subroutine, noEnd: number | undefined, status: CascadeRow['status']) {
    this.instruction = instruction
    this.noEnd = noEnd || undefined
    this.status = status
  }

  get label() { return describeSub(this.instruction, this.noEnd).label }
  get labelMessage() { return describeSub(this.instruction, this.noEnd).labelMessage }
}

// refreshSubs keeps surviving objects even if a variable row changes index.
// Keep those identities on the server. Only public labels and outcomes cross
// the projection boundary, never the effects, break sources or hand cards.
type LiveCascade = Omit<Cascade, 'owner' | 'event' | 'action'> & { owners?: EventRef }

export class Resolution {
  readonly view: LiveCascade
  private rows = new Map<Subroutine, LiveCascadeRow>()

  constructor(seq: number, ice: Piece, standalone: boolean) {
    this.view = { seq, ice: { id: ice.id, uid: ice.uid }, rows: [], complete: false }
    if (standalone) this.view.standalone = true
  }

  sync(subs: Run['subs'], replacement?: Subroutine, noEnd?: number) {
    for (const [i, sub] of subs.entries()) {
      const previous = this.rows.get(sub)
      const { instruction, noEnd: blocked } = liveInstruction(sub, replacement, noEnd)
      if (previous) {
        if (sub.broken) previous.status = 'broken'
        if (previous.status === 'live') Object.assign(previous, { instruction, noEnd: blocked || undefined })
        continue
      }
      const row = new LiveCascadeRow(instruction, blocked, sub.broken ? 'broken' : 'live')
      this.rows.set(sub, row)
      this.view.rows.splice(i, 0, row)
    }
    if (this.rows.size > subs.length) {
      const present = new Set<Subroutine>(subs)
      for (const [sub, row] of this.rows)
        if (!present.has(sub) && row.status === 'live') row.status = 'skipped'
    }
  }

  // A cascade can retain rows that disappeared from a variable-length
  // encounter. Check the original occurrences, never a refreshed list.
  matches(active?: CascadeRow) {
    if (this.view.complete) return false
    const { rows } = this.view
    if (this.view.standalone)
      return !this.rows.size && rows.length === 1 && rows[0] === active && active.status === 'resolving'
    if (rows.length !== this.rows.size) return false
    const pending = new Set(rows)
    for (const [sub, row] of this.rows) {
      if (!(sub instanceof EncounterRow) || !pending.delete(row)) return false
      const fired = row.status === 'fired' || row.status === 'resolving'
      if ((row.status === 'resolving') !== (row === active) || fired !== sub.fired ||
          (row.status === 'broken') !== sub.broken) return false
      if (fired && row.instruction !== (sub.settled?.replacement ?? sub)) return false
    }
    return true
  }

  resolve(sub: Subroutine, instruction: Subroutine, owners: EventRef, noEnd?: number): CascadeRow {
    // Only this resolution advances, even when its effect fires another
    // copy of the same ice or yields an intervening private decision.
    this.view.owners = owners
    const row = this.rows.get(sub) ?? new LiveCascadeRow(instruction, noEnd, 'resolving')
    if (this.view.standalone) this.view.rows.push(row)
    row.instruction = instruction
    row.noEnd = noEnd || undefined
    row.status = 'resolving'
    return row
  }
}

// An input can complete multiple nested resolutions, or stop in the
// middle of one. Keep open encounters until they finish, and completed
// ones for this input only, in completion order.
export class Cascades {
  private serial = 0
  private open: LiveCascade[] = []
  private closed: LiveCascade[] = []
  current?: CascadeRow

  begin(ice: Piece, standalone = false) {
    if ((!ice.installedOrEncountered && ice.zone !== 'discard') || !isVisible('runner', ice)) return
    const resolution = new Resolution(++this.serial, ice, standalone)
    this.open.push(resolution.view)
    return resolution
  }

  // The firing row and its owner survive a paused instruction. A nested
  // trigger gets its own scope, even when it fires on the same piece of ice.
  firingEntry(row = this.current, source?: Piece) {
    return row && this.open.findLast(c => (!source || c.ice.uid === source.uid) && c.rows.includes(row))?.owners
  }

  get pending(): readonly Cascade[] { return this.open }

  finish(resolution?: Resolution) {
    if (!resolution) return
    const { view } = resolution
    for (const row of view.rows) if (row.status === 'live') row.status = 'skipped'
    view.complete = true
    this.open.pop()
    if (this.closed.length === 8) this.closed.shift()
    this.closed.push(view)
  }

  effect(effect: CascadeEffect, row = this.current) {
    if (row) (row.effects ??= []).push(effect)
  }

  prevent(effect: NonNullable<CascadeRow['prevented']>[number], row = this.current) {
    if (row) (row.prevented ??= []).push(effect)
  }

  balance(kind: 'credits' | 'tags', side: Side, before: number, after: number) {
    if (this.current && before !== after) this.effect({ kind, side, before, after })
  }

  reset(conceded = false) {
    this.closed.length = 0
    if (conceded) this.open.length = 0
  }

  restoreOwners(viewer: Viewer, recorded: Cascade[]) {
    for (const cascade of [...this.closed, ...this.open]) {
      const saved = recorded.find(c => c.seq === cascade.seq)
      if (!saved?.event && typeof saved?.owner !== 'number') continue
      const empty = { corp: 0, runner: 0, omni: 0, spectator: 0 }
      const owners = cascade.owners
      cascade.owners = {
        ...empty, ...owners,
        ...(typeof saved.owner === 'number' && { [viewer]: saved.owner }),
        ...(saved.event && { events: { ...empty, ...owners?.events, [viewer]: saved.event } }),
        ...(saved.action && { action: saved.action }),
      }
    }
  }

  project(viewer: Viewer = 'omni'): Cascade[] | undefined {
    if (!this.open.length && !this.closed.length) return
    return [...this.closed, ...this.open].map(({ owners, ...c }) => ({
      ...c,
      owner: owners?.[viewer] || 'legacy',
      ...(owners?.events?.[viewer] && { event: owners.events[viewer] }),
      ...(owners?.action && { action: owners.action }),
      ice: { ...c.ice },
      rows: c.rows.map(row => ({
        label: row.label, labelMessage: row.labelMessage, status: row.status,
        ...(row.effects && { effects: row.effects.map(effect => ({ ...effect })) }),
        ...(row.prevented && { prevented: row.prevented.map(effect => ({ ...effect })) }),
      })),
    }))
  }
}
