import assert from 'node:assert/strict'
import test from 'node:test'
import { captureFacts, projectFacts, type Facts } from '../../engine/observables.ts'
import { applyStateDelta, stateDelta } from '../../engine/stateDelta.ts'

function save(previous: Facts | undefined, boards: Parameters<typeof captureFacts>[0]) {
  const bytes = JSON.stringify(stateDelta(previous, captureFacts(boards)))
  const facts = applyStateDelta<Facts>(previous, JSON.parse(bytes))
  assert.deepEqual(projectFacts(facts), boards)
  return { facts, bytes }
}

test('a revealed HQ slot shares a card fact without leaking its handle to spectators or a later breach', () => {
  const card = { uid: 'secret-hand-uid', id: 'hedge_fund' }
  const common = { servers: [{ id: 'remote1', ice: [{ uid: 'public-ice', strength: 6 }] }] }
  const board = (face: { uid: string }) => ({ ...common, corp: { hand: [face] } })
  const seats = { corp: board(card), runner: board({ uid: 'hidden-0' }), omni: board(card) }
  const opening = save(undefined, { ...seats, spectator: board({ uid: 'hidden-corp-0' }) })
  for (const field of ['public-ice', 'secret-hand-uid', 'hedge_fund'])
    assert.equal(opening.bytes.split(field).length, 2)
  const reveal = save(opening.facts, { ...projectFacts(opening.facts), runner: board(card) })
  assert.doesNotMatch(reveal.bytes, /public-ice/)
  const closed = save(reveal.facts, seats)
  assert.equal(projectFacts(closed.facts).spectator, undefined)
  assert.deepEqual(projectFacts(opening.facts).runner, seats.runner)
})

test('private R&D access advances only the authorized logs and preserves independent event coordinates', () => {
  const lines = Array.from({ length: 18 }, (_, turn) => ({ kind: 'run', turn }))
  const access = { kind: 'run', message: { key: 'Access {card}', args: { card: 'Project Beale' } } }
  const prior = { events: [{ kind: 'run', at: 18 }], logCount: 18, logMessages: lines }
  const seats = { corp: prior, runner: prior, omni: prior, spectator: prior }
  const opening = save(undefined, seats)
  const privateView = {
    events: [...prior.events, { kind: 'run', access: { from: 'rd', id: 'project_beale' }, at: 19 }],
    logCount: 19, logMessages: [...lines.slice(1), access],
  }
  const step = save(opening.facts, { ...seats, runner: privateView, omni: privateView })
  assert.equal(step.bytes.split('project_beale').length, 2)
  const end = (view: typeof privateView) => ({
    events: [...view.events, { kind: 'run', at: view.logCount + 1 }],
    logMessages: [...view.logMessages.slice(1), { kind: 'run', message: { key: 'Run ends' } }],
    logCount: view.logCount + 1,
  })
  const next = save(step.facts, { corp: end(prior), runner: end(privateView), omni: end(privateView), spectator: end(prior) })
  assert.doesNotMatch(next.bytes, /project_beale|Project Beale|"turn":1[0-7]/)
  assert.equal(next.bytes.split('Run ends').length, 2)
})

test('shared captions preserve independent causes without revealing another seat’s print or ordinal', () => {
  const seat = (at: number, cause: object) => ({ logCount: at + 1, logMessages: [
    { kind: 'other', message: { key: 'Paid ability' }, cause },
    { kind: 'other', message: { key: 'Draw a card' }, cause: { kind: 'entry', at } },
  ] })
  const source = { kind: 'card', id: 'karuna', uid: 'private-copy' }
  const { bytes, facts } = save(undefined, {
    corp: seat(5, source), runner: seat(4, { kind: 'hidden' }),
    omni: seat(6, source), spectator: seat(3, { kind: 'hidden' }),
  })
  assert.equal(bytes.split('Draw a card').length, 2)
  assert.equal(bytes.split('Paid ability').length, 2)
  assert.doesNotMatch(JSON.stringify(projectFacts(facts, 'runner')), /karuna|private-copy/)
})

test('a visibility table cannot overlap, add an absent seat or be smuggled in through a message', () => {
  const invalid = (table: unknown[]) => ({ audience: 3, board: { focus: { $v: table } } })
  for (const table of [[3, 'open', 1, 'secret'], [4, 'secret'], [2], []])
    assert.throws(() => projectFacts(invalid(table)), /Invalid observable/)
  assert.throws(() => captureFacts({ corp: { logMessages: [{ $v: [1, 'secret'] }] } }), /Invalid observable/)
})
