import * as L from '../../engine/logMessages.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { type Match } from '../../server/model.ts'
import { deal, decode, restoreGame, type Step } from '../../server/recording.ts'
import { encode } from './legacyRecording.ts'
import { spectatorSnapshot } from '../../server/spectator.ts'
import { version } from '../../version.ts'

function table(): Match {
  return {
    id: 'game', title: 'Table', room: 'room-secret', spectators: true,
    at: 0, revision: 0, head: 0, branch: 0, version, seed: 'central access',
    seats: {
      corp: { name: 'A', owner: 'owner-c', account: true, ready: true, deck: decks['starter-corp'] },
      runner: { name: 'B', owner: 'owner-r', ready: true, deck: decks['starter-runner'] },
    },
    memory: {}, shares: [], votes: [], allowSpectatorChat: false,
    messages: [{ side: 'corp', text: 'chat-secret', n: 1, at: 1, name: 'A', owner: 'owner-c' }],
  }
}

test('public observers see counts and public effects without private card, hand or table data', () => {
  const m = table(), g = deal(m)
  const ice = g.corp.hand.find(p => p.card.type === 'ice')!
  const handUid = ice.uid
  assert.ok(g.install(ice, 'rd').next().done)
  g.gain('corp', 2, ice)
  assert.ok(g.damage(1, 'net', ice).next().done)
  // Identical text in both private histories is still not a public entry.
  g.log(L.event(L.msg('peek-secret')), 'corp')
  g.log(L.event(L.msg('peek-secret')), 'runner')
  const snap = spectatorSnapshot(m, { frame: g.frame(), parent: -1, rev: 0 })
  assert.deepEqual(snap.spectator, { corp: '@A', runner: 'Guest · B' })
  const { view } = snap
  for (const side of ['corp', 'runner'] as const) {
    assert.equal(view[side].hand.length, g[side].hand.length)
    assert.ok(view[side].hand.every(f => !f.id && f.uid.startsWith('hidden-')))
    assert.equal(view[side].deckOrder, undefined)
    assert.equal(view[side].identity.id, g[side].identity.id)
  }
  const wire = JSON.stringify(snap)
  for (const secret of [m.seed, m.room!, 'owner-c', 'owner-r', 'peek-secret', 'chat-secret', handUid, ice.id, ice.card.title])
    assert.ok(!wire.includes(secret))
  assert.deepEqual(view.actions, [])
  assert.equal(view.logCount, g.project('runner').logCount! - 1)
  assert.equal(view.events?.find(e => e.kind === 'install')?.uid, ice.uid)
  assert.deepEqual(view.events?.find(e => e.kind === 'damage')?.lost, [{ id: view.runner.discard[0].id }])
  assert.equal(view.resources?.[0].amount, 2)
  assert.ok(g.rez(ice, Infinity).next().done)
  assert.equal(g.project('spectator').servers.find(s => s.id === 'rd')!.ice[0].id, ice.id)
})

test('public access reports HQ without order or handles and hides unrevealed R&D cards', () => {
  for (const target of ['hq', 'rd']) {
    const g = deal(table())
    const act = (kind: string) => {
      const v = g.project(g.actingSeat)
      const a = v.actions.find(a => a.kind === kind && (kind !== 'run' || a.server === target))
      assert.ok(a)
      g.apply(v.side, a.key)
    }
    for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn']) act(kind)
    if (g.actingSeat === 'corp') act('select')
    act('run')
    act('continue')
    const { runner, spectator: view } = g.frame()
    assert.ok(view && runner.focus?.id)
    assert.equal(view.phase, 'access')
    assert.equal(view.focus, undefined)
    assert.equal(view.prompt, undefined)
    assert.ok(view.corp.hand.every(f => !f.id))
    assert.ok(!JSON.stringify(view).includes(runner.focus.uid))
    const accessed = view.events?.some(e => e.kind === 'run' && e.access?.id === runner.focus!.id)
    assert.equal(accessed, target === 'hq')
    assert.equal(view.log.includes(runner.log.at(-1)!), target === 'hq')
  }
})

test('revoking spectators preserves saved play and never falls back to another view', async () => {
  const m = table(), g = deal(m)
  const frame = g.frame()
  const head = { rev: 0, parent: -1, frame }
  const opening: Step = { ...head, side: 'corp', key: '', frame: encode(frame, g.menu(), g.recoveryDigest()) }
  const restore = () => restoreGame(m, [opening], async () => new Map([[0, opening]]))
  const restored = await restore()
  assert.deepEqual(restored.frame().spectator, frame.spectator)
  assert.throws(() => spectatorSnapshot(m, { ...head, frame: { ...frame, spectator: undefined } }))
  m.spectators = false
  assert.throws(() => spectatorSnapshot(m, head))
  const closed = await restore()
  assert.equal(closed.frame().spectator, undefined)
  assert.deepEqual(closed.frame().corp, frame.corp)
  assert.deepEqual(closed.frame().runner, frame.runner)
})

function recording(m: Match) {
  const g = deal(m), path: Step[] = []
  function save(side: Step['side'], key: string) {
    const rev = path.length
    path.push({ rev, parent: rev - 1, side, key, frame: encode(g.frame(), g.menu(), g.recoveryDigest()) })
    m.head = rev
  }
  save('corp', '')
  function record(key: string) {
    const side = g.actingSeat, parentDigest = g.recoveryDigest()
    const input = g.record(side, key)
    save(side, JSON.stringify({ key, input, parentDigest }))
  }
  const restore = () => restoreGame(m, path, async () => new Map(path.map(step => [step.rev, step])))
  return { g, path, record, restore }
}

test('a save between trace bids restores the public strengths and the Runner’s pending keys', async () => {
  const m = table()
  m.seats.corp.deck = { ...decks['starter-corp'], cards: { winchester: 20 } }
  const { g, record, restore } = recording(m)
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez', 'continue', 'choice']) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(a => a.kind === kind && (!a.server || a.server === 'hq') && (kind !== 'choice' || a.mode === 1))
    assert.ok(a)
    record(a.key)
  }
  const restored = await restore()
  const { runner, corp, spectator } = restored.frame()
  assert.deepEqual(runner.traceBid, {
    id: 'winchester', uid: runner.run!.ice, base: 4, corp: 1, link: 0, consequence: 'Trash 1 installed program',
    consequenceMessage: { key: 'Trash 1 installed program' },
  })
  for (const view of [corp, spectator!]) {
    assert.deepEqual(view.traceBid, runner.traceBid)
    assert.deepEqual(view.actions, [])
    assert.equal(view.prompt, undefined)
    assert.equal(view.focus, undefined)
  }
  const key = g.project('runner').actions.find(a => a.mode === 5)!.key
  restored.apply('runner', key)
  const event = restored.frame().spectator!.events!.find(e => e.kind === 'trace')!
  assert.equal(event.success, false)
  assert.equal(event.runner, 5)
})

test('a Cultivate save resumes mid-order and still checks the selected copy', async () => {
  const m = table()
  m.seats.corp.deck = { ...decks['starter-corp'], cards: { cultivate: 20 } }
  const { g, path, record, restore } = recording(m)
  for (const kind of ['keep', 'keep', 'play', 'select', 'select', 'select']) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(a => a.kind === kind)!
    record(a.key)
  }
  const restored = await restore()
  const { corp, runner, spectator } = restored.frame()
  assert.deepEqual(corp.pickProgress?.orderedPrints, ['cultivate'])
  assert.deepEqual(corp.pickSteps?.map(step => step.id), ['cultivate', 'cultivate', undefined])
  assert.equal(runner.pickSteps, undefined)
  assert.equal(spectator!.pickSteps, undefined)
  assert.equal(runner.pickProgress, undefined)
  assert.equal(spectator!.pickProgress, undefined)
  const next = corp.actions.at(-1)!
  const copy = restored.corp.deck.find(p => p.uid === next.card)
  assert.deepEqual(restored.record('corp', next.key), g.record('corp', g.project('corp').actions.at(-1)!.key))
  assert.equal(restored.corp.deck[1], copy)
  // Replacing the selected copy with an equally legal one must fail verification.
  const step = path.at(-1)!, previous = decode(path.at(-2)!)
  const other = previous.frame.corp.actions.findIndex(a => a.card === next.card)
  assert.ok(other >= 0)
  const move = JSON.parse(step.key!)
  move.key = previous.frame.corp.actions[other].key
  move.input.choice = previous.menu![other]
  step.key = JSON.stringify(move)
  await assert.rejects(restore(), /revision 6/)
})
