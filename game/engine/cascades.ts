import { labeled, type Message } from './messages.ts'
import type { Cascade, CascadeEffect, CascadeRow, Side } from '../types.ts'
import type { Piece, Run, Subroutine } from './api.ts'
import { isVisible } from './projection.ts'
import { describeSub } from './encounterSubs.ts'

// refreshSubs keeps surviving objects even if a variable row changes index.
// Keep those identities on the server. Only public labels and outcomes cross
// the projection boundary, never the effects, break sources or hand cards.
export class Resolution {
  readonly view: Cascade
  private rows = new Map<Subroutine, CascadeRow>()

  constructor(seq: number, ice: Piece, standalone: boolean) {
    this.view = { seq, ice: { id: ice.id, uid: ice.uid }, rows: [], complete: false }
    if (standalone) this.view.standalone = true
  }

  sync(subs: Run['subs'], replacement?: Subroutine, noEnd?: number) {
    for (const [i, sub] of subs.entries()) {
      const previous = this.rows.get(sub)
      const { label, labelMessage } = sub.settled ?? describeSub(replacement ?? sub, noEnd)
      if (previous) {
        if (sub.broken) previous.status = 'broken'
        if (previous.status === 'live') Object.assign(previous, { label, labelMessage })
        continue
      }
      const row: CascadeRow = { label, labelMessage, status: sub.broken ? 'broken' : 'live' }
      this.rows.set(sub, row)
      this.view.rows.splice(i, 0, row)
    }
    if (this.rows.size > subs.length) {
      const present = new Set<Subroutine>(subs)
      for (const [sub, row] of this.rows)
        if (!present.has(sub) && row.status === 'live') row.status = 'skipped'
    }
  }

  resolve(sub: Subroutine, labelMessage: Message): CascadeRow {
    const instruction = labeled(labelMessage)
    const row = this.rows.get(sub) ?? { ...instruction, status: 'resolving' }
    if (this.view.standalone) this.view.rows.push(row)
    Object.assign(row, instruction)
    row.status = 'resolving'
    return row
  }
}

// An input can complete multiple nested resolutions, or stop in the
// middle of one. Keep open encounters until they finish, and completed
// ones for this input only, in completion order.
export class Cascades {
  private serial = 0
  private open: Cascade[] = []
  private closed: Cascade[] = []
  current?: CascadeRow

  begin(ice: Piece, standalone = false) {
    if ((ice.zone !== 'installed' && ice.zone !== 'discard') || !isVisible('runner', ice)) return
    const resolution = new Resolution(++this.serial, ice, standalone)
    this.open.push(resolution.view)
    return resolution
  }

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

  project(): Cascade[] | undefined {
    if (!this.open.length && !this.closed.length) return
    return [...this.closed, ...this.open].map(c => ({
      ...c,
      ice: { ...c.ice },
      rows: c.rows.map(row => ({
        ...row,
        ...(row.effects && { effects: row.effects.map(effect => ({ ...effect })) }),
        ...(row.prevented && { prevented: row.prevented.map(effect => ({ ...effect })) }),
      })),
    }))
  }
}
