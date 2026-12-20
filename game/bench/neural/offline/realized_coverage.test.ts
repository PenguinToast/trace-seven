import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../../catalog.ts'
import type { BoardEvent, Side } from '../../../types.ts'
import { auditor, type Workload } from '../../rust/audit.ts'
import { trace } from '../../rust/oracle.ts'
import { Exposure, replay } from './realized_coverage.ts'

const spec: Workload = { seed: 'audit', games: 1, pairs: [[decks['starter-corp'], decks['starter-runner']]],
  live_ice: true, subroutines: true, captions: true, run_history: true, access_links: true,
  current_links: true, forced_passes: true }

test('multiple targets, repeated offers and singleton plays are distinct from voluntary game exposure', () => {
  const record = new Exposure(spec.pairs[0])
  const move = { kind: 'play', id: 'palisade' }
  const options = [move, move, { kind: 'credit' }]
  record.menu('corp', [move], options, 2)
  record.menu('corp', [move], options, 1)
  record.menu('runner', [], [{ kind: 'play', id: 'sure_gamble' }], 0)
  assert.equal(record.voluntary, 2)
  assert.deepEqual([...record.seen.offered], ['palisade'])
  assert.deepEqual([...record.seen.selected], ['palisade'])
  assert.deepEqual([...record.seen.forcedPlay], ['sure_gamble'])
})

test('seat events show indirect installs even when no hand menu offered the design', () => {
  const record = new Exposure(spec.pairs[0])
  const step = (items: Record<Side, BoardEvent[]>, extra = 0) => record.afterStep({ transcript: {
    eventWindow(side) { return { eventCount: items[side].length + extra, events: items[side] } },
  } })
  const install: BoardEvent = { kind: 'install', side: 'corp', id: 'palisade', at: 7,
    action: { kind: 'subroutine', id: 'drafter', key: 'unused', uid: 'ice' } }
  const events: Record<Side, BoardEvent[]> = { corp: [install], runner: [{ ...install, id: undefined }] }
  step(events)
  step(events)
  const all = record.finish()
  assert.deepEqual([...all.subroutineEvent], ['drafter'])
  assert.deepEqual([...all.enteredWithoutSelection], ['palisade'])
  assert.equal(all.offered.size, 0)
  assert.throws(() => step(events, 2), /Gap in seat events/)
})

test('a real manual tape preserves the accepted forced pass and voluntary counts and rejects a changed hash', () => {
  const tape: number[] = []
  let voluntary = 0
  for (const row of trace(spec.pairs[0], { seed: spec.seed, index: 0, mode: 'random', limit: 6000 })) {
    if (row.type !== 'step') continue
    if (row.actions.length === 1 && row.actions[0].kind === 'continue') continue
    tape.push(row.choice)
    if (row.actions.length > 1) voluntary++
  }
  const checked = auditor(spec)({ deal: 0, choices: tape, complete: true })
  const groups: Parameters<typeof replay>[3] = {}
  replay(spec, [tape], [checked], groups)
  assert.equal(groups.all.voluntary, voluntary)
  assert.equal(groups.all.singletons, tape.length - voluntary)
  assert.equal(groups.all.forcedPasses, checked.passes)
  assert(groups.all.forcedPasses > 0 && groups.all.games === 1)
  assert.deepEqual(groups.all, groups.starter)
  assert.throws(() => replay(spec, [tape], [{ ...checked, digest: 'changed' }], groups), /Changed receipt/)
  assert.equal(groups.all.games, 1)
})
