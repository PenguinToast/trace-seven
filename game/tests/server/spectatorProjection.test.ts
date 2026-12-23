import * as L from '../../engine/logMessages.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { seatView, type Match } from '../../server/model.ts'
import { deal, restoreGame, type Step } from '../../server/recording.ts'
import { archiveProjection, archiveStep, encodePosition, expandArchive, logProjection, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import { playedMove, type PlaybackMove } from '../../engine/playbackMove.ts'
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

test('revoking spectators preserves saved play and never falls back to another view', () => {
  const m = table(), g = deal(m)
  const frame = g.frame()
  const head = { rev: 0, parent: -1, frame }
  const { bytes } = archiveStep({ frame, menu: g.menu(), build: version }, { kind: 'opening' }, 0, undefined, g)
  const opening: Step = { ...head, side: 'corp', frame: bytes }
  const restore = () => restoreGame(m, [opening]).game
  const restored = restore()
  assert.deepEqual(restored.frame().spectator, frame.spectator)
  assert.throws(() => spectatorSnapshot(m, { ...head, frame: { ...frame, spectator: undefined } }))
  m.spectators = false
  assert.throws(() => spectatorSnapshot(m, head))
  const closed = restore()
  assert.equal(closed.frame().spectator, undefined)
  assert.deepEqual(closed.frame().corp, frame.corp)
  assert.deepEqual(closed.frame().runner, frame.runner)
  // The first delta after revocation must not inherit the public board.
  closed.apply('corp', frame.corp.actions.find(a => a.kind === 'keep')!.key)
  const base = expandArchive(readStored(bytes), 0)
  const next = archiveStep({ frame: closed.frame(), menu: closed.menu(), build: version },
    { kind: 'keep', actor: 'corp' }, 1, base, closed)
  const saved = readStored(next.bytes)
  assert.equal(saved.base, 0)
  assert.equal(expandArchive(saved, 1, base).boards.spectator, undefined)
  assert.ok(base.boards.spectator)
})

test('a retained caption takes its own current cause on each fork and leaves the previous seat logs intact', () => {
  const frame = deal(table()).frame()
  const cause = { kind: 'card', id: 'hedge_fund', uid: 'first' } as const
  const exposed = { ...L.event(L.msg('Card ability')), cause: { ...cause, uid: 'first' } }
  for (const view of [frame.corp, frame.runner, frame.spectator!]) {
    const line: L.StructuredLog = view === frame.corp ? exposed : { ...exposed, cause: { kind: 'hidden' } }
    view.logMessages!.push(line)
    view.log.push(line.raw)
    view.logCount!++
  }
  const start = archiveStep({ frame }, { kind: 'opening' }, 0)
  const write = (rev: number) => archiveStep({ frame }, { kind: 'keep', actor: 'corp' }, rev, start.base)
  const first = write(1)
  exposed.cause.uid = 'second'
  const second = write(2)
  for (const [saved, rev, uid] of [[first, 1, 'first'], [second, 2, 'second']] as const) {
    const base = expandArchive(readStored(saved.bytes), rev, start.base)
    const lastCause = (seat: 'corp' | 'runner' | 'spectator') =>
      (base.boards[seat]!.logMessages as L.StructuredLog[]).at(-1)!.cause
    assert.deepEqual(lastCause('corp'), { ...cause, uid })
    assert.deepEqual(lastCause('runner'), { kind: 'hidden' })
    assert.deepEqual(lastCause('spectator'), { kind: 'hidden' })
  }
  exposed.cause.uid = 'not a valid token'
  assert.throws(() => write(3), /Invalid recorded log/)
})

test('a warm archive reader rechecks inherited visibility when a table closes to spectators', () => {
  const g = deal(table())
  const frame = g.frame(true)
  const first = readStored(archiveStep({ frame }, { kind: 'opening' }, 0, undefined, g).bytes)
  const opening = expandArchive(first, 0)
  const corp = archiveProjection('corp')
  const publicLog = logProjection('spectator')
  assert.deepEqual(corp(first, opening), opening.boards.corp)
  const visible = publicLog(first, opening)
  assert.deepEqual(visible.board, opening.boards.spectator)
  assert.deepEqual(visible.messages.map(line => line.raw), frame.spectator!.log)
  assert.ok(!JSON.stringify(visible.board).includes(g.corp.hand[0].uid))

  g.apply('corp', frame.corp.actions.find(a => a.kind === 'keep')!.key)
  const closed = { ...g.frame(true), spectator: undefined }
  const keep = readStored(archiveStep({ frame: closed }, { kind: 'keep', actor: 'corp' }, 1, opening, g).bytes)
  const next = expandArchive(keep, 1, opening)
  assert.deepEqual(corp(keep, next), next.boards.corp)
  assert.throws(() => publicLog(keep, next), /Public log unavailable/)
  assert.throws(() => corp({ ...keep, hash: first.hash }, next), /incomplete/)

  // Keep the opening hand's spectator masks under the narrower audience.
  // Even with a valid checksum the cached subtree must fail validation.
  const facts = next.state.facts
  const board = { ...facts.board, corp: opening.state.facts.board.corp }
  const stale = readStored(encodePosition(keep, 1, { ...next.state, facts: { ...facts, board } }, opening))
  const invalid = expandArchive(stale, 1, opening)
  assert.throws(() => corp(stale, invalid), /Invalid observable audience/)
})

function recording(m: Match) {
  const g = deal(m), path: Step[] = []
  let base: ArchiveBase | undefined
  function save(side: Step['side'], move: PlaybackMove) {
    const rev = path.length
    const next = archiveStep({ frame: g.frame(true), menu: g.menu(), build: version }, move, rev, base, g)
    base = next.base
    path.push({ rev, parent: rev - 1, side, frame: next.bytes })
    m.head = rev
  }
  save('corp', { kind: 'opening' })
  function record(key: string) {
    const side = g.actingSeat
    const move = playedMove(g.project(side), key, {}, side, g.playbackMode(side, key))
    g.apply(side, key)
    save(side, move)
  }
  const restore = () => restoreGame(m, path).game
  return { g, record, restore }
}

test('central psi bids and their results reveal the title without tracking a hidden copy across accesses', () => {
  for (const server of ['hq', 'rd']) {
    const m = table()
    m.seats.corp.deck = { ...decks['starter-corp'], cards: { the_future_perfect: 20 } }
    const { g, record, restore } = recording(m)
    function act(kind: string) {
      const a = g.project(g.actingSeat).actions.find(a => a.kind === kind && (kind !== 'run' || a.server === server))
      assert.ok(a, kind)
      record(a.key)
    }
    for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn']) act(kind)
    if (g.actingSeat === 'corp') act('select')
    act('run')
    act('continue')
    const hidden = (server === 'hq' ? g.corp.hand : g.corp.deck).map(p => p.uid)
    const source = g.project('corp').psiBid!
    assert.equal(source.id, 'the_future_perfect')
    function check(game: typeof g) {
      const frame = game.frame()
      const views = [frame.spectator!, seatView(frame, 'runner')]
      if (server === 'rd') views.push(seatView(frame, 'corp'))
      for (const view of views) {
        const wire = JSON.stringify(view)
        assert.ok(hidden.every(uid => !wire.includes(uid)))
        const contest = view.psiBid ?? view.events!.find(e => e.kind === 'psi')!
        assert.equal(contest.uid, source.uid)
        assert.equal(contest.id, source.id)
      }
    }
    check(g)
    record(g.project('corp').actions.find(a => a.mode === 1)!.key)
    const restored = restore()
    check(restored)
    restored.apply('runner', g.project('runner').actions.find(a => a.mode === 0)!.key)
    check(restored)
  }
})

test('a save between trace bids restores the public strengths and the Runner’s pending keys', () => {
  const m = table()
  m.seats.corp.deck = { ...decks['starter-corp'], cards: { winchester: 20 } }
  const { g, record, restore } = recording(m)
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez', 'continue', 'choice']) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(a => a.kind === kind && (!a.server || a.server === 'hq') && (kind !== 'choice' || a.mode === 1))
    assert.ok(a)
    record(a.key)
  }
  const restored = restore()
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

test('a Cultivate save resumes mid-order and still checks the selected copy', () => {
  const m = table()
  m.seats.corp.deck = { ...decks['starter-corp'], cards: { cultivate: 20 } }
  const { g, record, restore } = recording(m)
  for (const kind of ['keep', 'keep', 'play', 'select', 'select', 'select']) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(a => a.kind === kind)!
    record(a.key)
  }
  const restored = restore()
  const { corp, runner, spectator } = restored.frame()
  assert.deepEqual(corp.pickProgress?.orderedPrints, ['cultivate'])
  assert.deepEqual(corp.pickSteps?.map(step => step.id), ['cultivate', 'cultivate', undefined])
  assert.equal(runner.pickSteps, undefined)
  assert.equal(spectator!.pickSteps, undefined)
  assert.equal(runner.pickProgress, undefined)
  assert.equal(spectator!.pickProgress, undefined)
  const next = corp.actions.at(-1)!
  const copy = restored.corp.deck.find(p => p.uid === next.card)
  restored.apply('corp', next.key)
  g.apply('corp', g.project('corp').actions.at(-1)!.key)
  assert.equal(restored.corp.deck[1], copy)
  assert.deepEqual(restored.corp.deck.map(p => p.uid), g.corp.deck.map(p => p.uid))
  assert.deepEqual(restored.frame(), g.frame())
})
