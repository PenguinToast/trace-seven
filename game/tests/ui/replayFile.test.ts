import assert from 'node:assert/strict'
import test from 'node:test'
import { cardAlias, english, joinMessages, msg } from '../../engine/messages.ts'
import { ReplayReadError } from '../../engine/messageError.ts'
import type { PlaybackMove } from '../../engine/playbackMove.ts'
import { compactTape } from '../../engine/recordedMessages.ts'
import { gzipSync } from 'node:zlib'
import { compactReplayVersion, maxReplayBytes, playbackVersion, replayFormatVersion, type Tape } from '../../protocol.ts'
import { importReplay } from '../../ui/table/importReplay.ts'
import { statusChange, summarizeChanges } from '../../ui/table/changeSummary.ts'
import { expandReplay, openReplay, replayJSON, replayOptions } from '../../ui/table/replayFile.ts'
import { sabotagedHQ, zoneMoves } from '../../ui/table/zoneMoves.ts'
import { rdLosses } from '../../ui/table/cardLoss.ts'
import { boardEvents } from '../../logEvents.ts'
import { eventNumber } from '../../engine/eventWindow.ts'
import type { BoardEvent, Player, Side, View } from '../../types.ts'

// Browser tests begin with recorded facts. Keep identities, handles, event
// order and per-seat omissions explicit so the assertions exercise the
// importer and renderer even if live rules later change the same action.
const face = (id: string, uid = id) => ({ id, uid })
function player(id: string): Player {
  return { identity: face(id), hand: [], discard: [], scored: [], other: [], deck: 0,
    clicks: 3, credits: 5, handSize: 5, goal: 7, points: 0 }
}
function position(perspective: Tape['perspective'], events: BoardEvent[] = [], captions?: string[]): View {
  const side = perspective === 'omni' ? 'corp' : perspective
  const corp = player('the_syndicate_profit_over_principle'), runner = player('the_catalyst_convention_breaker')
  if (perspective === 'omni') {
    corp.deckOrder = []
    runner.deckOrder = []
  }
  const log = captions ?? Array<string>(events.at(-1)?.at ?? 0).fill('Opening deal')
  return {
    side, turn: 1, active: side, decision: side, phase: 'action', actions: [],
    corp, runner, rig: [], servers: [{ id: 'rd', label: 'R&D', root: [], ice: [] }],
    log, logCount: log.length, events, eventCount: events.length,
  }
}
function both(view: (seat: Side) => View) {
  return { runner: view('runner'), corp: view('corp') }
}

function recording(perspective: Tape['perspective'], views: Tape['views'], decisions = ['Opening deal', 'Decision']): Tape {
  return {
    formatVersion: replayFormatVersion, version: 'earlier-rules', branch: 2, perspective,
    cardBacks: { corp: 'Orbit', runner: 'Koi' }, decisions, views,
  }
}

function flatline(perspective: Tape['perspective']) {
  const before = position(perspective, [], ['Opening deal'])
  const after = position(perspective, [
    { kind: 'damage', at: 2, type: 'net', amount: 8, source: 'karuna', lethal: true, lost: [] },
  ], ['Opening deal', 'Runner suffers 8 net damage · Karunā', 'Corp wins · Flatline'])
  after.phase = 'finished'
  after.winner = 'corp'
  after.winCondition = 'flatline'
  after.reason = 'Flatline'
  after.flatline = { kind: 'damage', type: 'net', amount: 8, source: 'karuna', grip: 5, tags: 0 }
  return recording(perspective, [before, after], ['Opening deal', 'corp · Fire subroutines'])
}
const json = (value: unknown) => new Blob([JSON.stringify(value)])

async function replayViews(perspective: Tape['perspective'], views: Tape['views'], decisions?: string[]) {
  return (await importReplay(json(recording(perspective, views, decisions)))).tape.views
}

test('Replays retain each of The Artist’s limits independently and accept older boards without them', async () => {
  for (const seat of ['runner', 'corp'] as const) {
    const file = recording(seat, [false, true].map(used => {
      const v = position(seat)
      v.rig = [{ ...face('the_artist'), turnLimits: [{ label: 'Gain a credit', used }, { label: 'Draw a card', used: false }] }]
      return v
    }))
    const { tape } = await importReplay(json(file))
    assert.deepEqual(tape.views.map(v => v.rig[0].turnLimits?.map(t => t.used)), [[false, false], [true, false]])
    for (const v of file.views) delete v.rig[0].turnLimits
    const older = await importReplay(json(file))
    assert.ok(older.tape.views.every(v => !v.rig[0].turnLimits))
  }
})

test('Direct Access disables both identities from server selection through the final shuffle choice in either replay', async () => {
  const corp = face('haas_bioroid_precision_design')
  const event = face('direct_access')
  for (const seat of ['runner', 'corp'] as const) {
    const ready = position(seat)
    ready.corp.identity = corp
    ready.corp.handSize = 6
    ready.corp.handSizeSources = [{ ...corp, amount: 1 }]
    const playing = structuredClone(ready)
    playing.corp.handSize = 5
    delete playing.corp.handSizeSources
    for (const side of ['runner', 'corp'] as const)
      playing[side].identity.suppressed = { source: event.id, until: 'event' }
    const encounter = { ...playing, run: { server: 'hq', position: 1, phase: 'encounter-ice' } }
    const change = (from: number, to: number): View['statChanges'] => [
      { stat: 'handSize', side: 'corp', from, to, cause: { kind: 'card', ...corp } },
      ...(['corp', 'runner'] as const).map(side => ({
        stat: 'suppression' as const, side, uid: ready[side].identity.uid, from: 6 - from, to: 6 - to,
        cause: { kind: 'card' as const, ...event },
      })),
    ]
    const views = await replayViews(seat, [ready, { ...playing, statChanges: change(6, 5) },
      encounter, playing, { ...ready, statChanges: change(5, 6) }],
      ['Ready', 'Play', 'Run HQ', 'Resolve ice', 'Shuffle'],
    )
    for (const side of ['runner', 'corp'] as const) {
      const disabled = { source: event.id, until: 'event' }
      assert.deepEqual(views.map(v => v[side].identity.suppressed), [undefined, disabled, disabled, disabled, undefined])
    }
    const changes = views.slice(1).map((v, i) => summarizeChanges(views[i], v).targets
      .flatMap(t => t.suppression ?? []))
    assert.deepEqual(changes, [['off', 'off'], [], [], ['on', 'on']])
    const source = { uid: corp.uid, id: corp.id }
    const limits = views.slice(1).flatMap((v, i) => summarizeChanges(views[i], v).targets.flatMap(t => t.handLimit ?? []))
    assert.deepEqual(limits, [{ from: 6, to: 5, source }, { from: 5, to: 6, source }])
  }
})

test('Word on the Street offsets a score without becoming a second scored agenda in either replay', async () => {
  const word = face('word_on_the_street'), office = face('offworld_office')
  for (const seat of ['runner', 'corp'] as const) {
    const before = position(seat)
    before.rig = [word]
    const after = position(seat, [
      { kind: 'addToScore', side: 'corp', ...word, points: -1, at: 1 },
      { kind: 'score', side: 'corp', ...office, points: 2, from: 'remote1', at: 2 },
      { kind: 'effect', type: 'gain', at: 3 },
    ])
    after.corp.scored = [word, office]
    after.corp.points = 1
    after.corp.credits = 12
    after.resources = [{ side: 'corp', kind: 'credits', amount: 7, source: 'Offworld Office',
      sourceId: office.id, sourceUid: office.uid, owner: 3, cause: { kind: 'event', event: 3 } }]
    const [a, b] = await replayViews(seat, [before, after])
    const { rows } = summarizeChanges(a, b)
    assert.equal(b.corp.points - a.corp.points, 1)
    const visible = rows.filter(row => row.award)
    assert.deepEqual(visible.map(r => [r.award?.kind, r.award?.id, r.award?.points]), [
      ['addToScore', word.id, -1], ['score', office.id, 2],
    ])
    assert.equal(rows.flatMap(r => r.deltas).find(d => d.sourceId === office.id)?.amount, 7)
  }
})

test('A negative score from R&D publishes the chosen card without counting it as a steal', async () => {
  const trap = face('nightmare_archive')
  const before = position('runner')
  assert.ok(!JSON.stringify(before).includes(trap.id))
  const after = position('runner', [
    { kind: 'run', side: 'runner', access: { id: trap.id, from: 'rd', index: 1 }, at: 1 },
    { kind: 'addToScore', side: 'runner', ...trap, from: 'rd', points: -1, at: 2 },
  ])
  after.runner.scored = [trap]
  after.runner.points = -1
  const [a, b] = await replayViews('runner', [before, after])
  const awards = summarizeChanges(a, b).rows.flatMap(row => row.award ?? [])
  assert.deepEqual(awards.map(e => [e.kind, e.side, e.from, e.id, e.uid, e.points]), [
    ['addToScore', 'runner', 'rd', trap.id, b.runner.scored[0].uid, -1],
  ])
  assert.equal(b.runner.points, -1)
  assert.ok(!boardEvents(a, b).some(e => e.kind === 'steal'))
})

test('Nihilo Agent gives and clears both statuses with one public source, including in replay', async () => {
  for (const clear of [false, true]) {
    const agent = face('nihilo_agent')
    for (const seat of ['runner', 'corp'] as const) {
      const before = position(seat), after = position(seat)
      before.corp.badPub = before.runner.tags = clear ? 1 : 0
      after.corp.badPub = after.runner.tags = clear ? 0 : 1
      for (const v of [before, after]) v.servers[0].root = [{ ...agent, rezzed: true }]
      const source = { source: 'Nihilo Agent', sourceId: agent.id, sourceUid: agent.uid, amount: clear ? -1 : 1 }
      after.resources = [{ side: 'runner', kind: 'tags', ...source }, { side: 'corp', kind: 'badPub', ...source }]
      const [a, b] = await replayViews(seat, [before, after])
      for (const kind of ['tags', 'badPub'] as const) {
        const change = statusChange(a, b, kind)
        assert.equal(change?.amount, clear ? -1 : 1)
        assert.equal(change?.source?.sourceId, agent.id)
        assert.equal(change?.source?.sourceUid, agent.uid)
        assert.equal(statusChange(a, { ...b, resources: undefined }, kind)?.source, undefined)
      }
    }
  }
})

test('A Running Hot replay separates the action cost from three new clicks, even for the Corp', async () => {
  const event = face('running_hot')
  for (const seat of ['runner', 'corp'] as const) {
    const before = position(seat), after = position(seat)
    before.runner.clicks = 4
    after.runner.clicks = 6
    after.runner.discard = [event]
    after.clickChanges = [
      { side: 'runner', before: 4, amount: -1 },
      { side: 'runner', before: 3, amount: 3, source: event },
    ]
    const [a, b] = await replayViews(seat, [before, after])
    const clicks = summarizeChanges(a, b).targets.find(t => t.clicks)
    assert.deepEqual(clicks?.clicks, {
      from: 4, to: 6, effects: [
        { side: 'runner', before: 4, amount: -1 },
        { side: 'runner', before: 3, amount: 3, source: { uid: event.uid, id: event.id } },
      ],
    })
    assert.match(clicks!.label!, /Running Hot/)
    // Old recordings and skipped decisions can still show the net
    // balance change but cannot attribute it to that last event.
    for (const after of [{ ...b, clickChanges: undefined }, { ...b, runner: { ...b.runner, clicks: 5 } }]) {
      const fallback = summarizeChanges(a, after).targets.find(t => t.clicks)
      assert.equal(fallback?.clicks?.to, after.runner.clicks)
      assert.equal(fallback?.clicks?.effects, undefined)
    }
  }
})

test('Both replay seats keep the right copy’s temporary strength after Fully break passes the ice', async () => {
  const ice = face('palisade'), tool = face('marjanah', 'second')
  for (const seat of ['runner', 'corp'] as const) {
    const before = position(seat)
    before.rig = [face('marjanah', 'first'), tool].map(f => ({ ...f, strength: 1 }))
    before.servers[0].ice = [{ ...ice, rezzed: true, strength: 4 }]
    const pumps: BoardEvent[] = [1, 2, 3].map(from => ({ kind: 'run', side: 'runner', at: from,
      boost: { source: tool.uid, ice: ice.uid, from, to: from + 1, ...(from === 3 && { matched: 4 }) } }))
    const after = position(seat, [...pumps, { kind: 'run', side: 'runner', at: 4,
      break: { source: tool, ice, indices: [0], live: 0, full: true } }])
    after.rig = before.rig
    after.servers = before.servers
    const [a, b] = await replayViews(seat, [before, after])
    assert.equal(b.rig.find(f => f.uid === tool.uid)!.strength, 1)
    const boosts = boardEvents(a, b).flatMap(e => e.kind === 'run' && e.boost ? [e.boost] : [])
    assert.deepEqual(boosts, [1, 2, 3].map(from => ({
      source: tool.uid, ice: ice.uid, from, to: from + 1, ...(from === 3 && { matched: 4 }),
    })))
    const rows = summarizeChanges(a, b).rows.filter(row => row.break)
    assert.equal(rows.length, 1)
    assert.match(rows[0].label, /Strength 1 → 4/)
  }
})

test('HQ discards depart anonymously even when replaying with open hands on the Runner side', () => {
  const before = position('omni')
  before.corp.hand = [face('hedge_fund')]
  const after = position('omni', [
    { kind: 'transfer', side: 'corp', from: 'hand', destination: 'discard', handUid: 'hedge_fund', at: 1 },
    { kind: 'discard', side: 'corp', count: 1, at: 2 },
  ])
  after.corp.discard = [face('hedge_fund')]
  function discards(side: 'corp' | 'runner') {
    const from = { ...before, side }, to = { ...after, side }
    return zoneMoves(boardEvents(from, to), from, to, true).discards
  }
  assert.ok(discards('corp')[0].uid)
  assert.deepEqual(discards('runner').map(d => [d.uid, d.id]), [[undefined, undefined]])
})

test('Magdalene’s discard resolves in pick order before the install, once per replay perspective', async () => {
  const a = face('cezve', 'first'), b = face('cezve', 'second')
  const chosen = [a.uid, b.uid]
  const before = both(seat => {
    const v = position(seat)
    v.runner.hand = seat === 'runner' ? [b, a] : [{ uid: 'hidden-0' }, { uid: 'hidden-1' }]
    return v
  })
  const offered = both(seat => {
    const v = position(seat, [a, b].map(({ id, uid }, i) => ({
      kind: 'transfer', side: 'runner', from: 'hand', destination: 'discard', id,
      ...(seat === 'runner' && { handUid: uid }), at: 1, offset: i + 1,
    })))
    v.runner.discard = [a, b]
    return v
  })
  const installed = both(seat => {
    const v = position(seat, [...offered[seat].events!,
      { kind: 'install', side: 'runner', ...b, zone: 'discard', source: 'magdalene_keino_chemutai_cryptarchitect', at: 2 },
      { kind: 'discard', side: 'runner', count: 2, at: 3 }])
    v.runner.discard = [a]
    v.rig = [b]
    return v
  })
  for (const seat of ['runner', 'corp'] as const) {
    const file = recording(seat,
      [before[seat], offered[seat], installed[seat]],
      ['Hand', 'Discard two', 'Install Cezve'],
    )
    const { tape } = await importReplay(json(file))
    const [from, choice, after] = (await importReplay(replayJSON(tape))).tape.views
    const first = zoneMoves(boardEvents(from, choice), from, choice)
    assert.deepEqual(first.discards.map(m => m.uid), seat === 'runner' ? chosen : [undefined, undefined])
    assert.deepEqual(first.discards.map(m => m.id), [a.id, b.id])
    assert.deepEqual(first.transfers, [])
    const resolved = boardEvents(choice, after)
    assert.ok(resolved.some(e => e.kind === 'discard' && e.count === 2))
    assert.deepEqual(zoneMoves(resolved, choice, after).discards, [])
  }
  const view = offered.corp
  const withoutPrints = view.events!.map(e => e.kind === 'transfer' ? { ...e, id: undefined } : e)
  const views = [before.corp, { ...view, events: withoutPrints }]
  const [hand, legacy] = await replayViews('corp', views)
  assert.deepEqual(zoneMoves(boardEvents(hand, legacy), hand, legacy).discards.map(m => m.id), [undefined, undefined])

  for (const invalid of [{ side: 'corp' }, { from: 'deck' }, { destination: 'hand' }, { id: 'invalid' }]) {
    const events = view.events!.map(e => e.kind === 'transfer' && e.id ? { ...e, ...invalid } : e)
    const file = { ...recording('corp', views), views: [before.corp, { ...view, events }] }
    await assert.rejects(importReplay(json(file)), /Invalid position/)
  }
})

test('Sabotage records the actual split once and keeps the trashed cards private even after replay export', async () => {
  const ids = ['nico_campaign', 'palisade', 'nico_campaign']
  const before = both(seat => {
    const v = position(seat)
    v.corp.hand = [seat === 'corp' ? face(ids[0]) : { uid: 'hidden-0' }]
    v.corp.deck = 2
    return v
  })
  const after = both(seat => position(seat, [{
    kind: 'sabotage', side: 'corp', hq: 1, rd: 2, at: 1, cause: { kind: 'rule', rule: 'setup' },
    ...(seat === 'corp' && { ids }),
  }], ['Sabotage 3 · 1 from HQ · 2 from R&D']))
  for (const seat of ['runner', 'corp'] as const) {
    const [from, to] = await replayViews(seat, [before[seat], after[seat]])
    const [event] = boardEvents(from, to)
    assert.deepEqual(boardEvents(from, to), [{
      kind: 'sabotage', side: 'corp', hq: 1, rd: 2, at: event.at,
      cause: { kind: 'rule', rule: 'setup' }, ...(seat === 'corp' && { ids }),
    }])
    assert.equal(event.kind, 'sabotage')
    assert.deepEqual(rdLosses(event, seat), seat === 'corp'
      ? ids.slice(1).map(id => ({ id, facedown: true })) : [])
    assert.deepEqual(sabotagedHQ([event], from.corp.hand, to.corp.hand), seat === 'corp' ? from.corp.hand : [])
    const rows = summarizeChanges(from, to).rows.filter(r => r.side === 'corp')
    assert.equal(rows.length, 1)
    assert.equal(rows[0].label, 'Sabotage 3 · 1 from HQ · 2 from R&D')
    assert.deepEqual(rows[0].faces?.map(f => f.id), seat === 'corp' ? ids : undefined)
    assert.equal(rows[0].revealed, undefined)
  }
  assert.equal(after.runner.events?.[0].kind, 'sabotage')
  assert.ok(!JSON.stringify(after.runner).includes(ids[0]))
})

test('R&D trash receipts retain the original Archives visibility without exposing a private printing or deck handle', async () => {
  const hidden = face('nico_campaign'), visible = face('palisade', 'first'), duplicate = face('palisade', 'second')
  const before = both(seat => position(seat))
  const after = both(seat => {
    const v = position(seat, [hidden, visible, duplicate].map(({ id }, i) => ({
      kind: 'trash', side: 'corp', zone: 'deck', from: 'rd', at: i + 1,
      ...(seat === 'corp' ? { id, facedown: !i } : i ? { id } : {}),
    })))
    // Archives can be breached before the next snapshot.
    v.corp.discard = [hidden, visible, duplicate]
    return v
  })
  for (const seat of ['corp', 'runner'] as const) {
    const [from, to] = await replayViews(seat, [before[seat], after[seat]])
    const losses = boardEvents(from, to).filter(e => e.kind === 'trash')
    assert.equal(losses.length, 3)
    assert.ok(losses.every(e => !e.uid))
    assert.deepEqual(losses.flatMap(e => rdLosses(e, seat)), seat === 'corp' ? [
      { id: hidden.id, facedown: true }, { id: visible.id, facedown: false }, { id: duplicate.id, facedown: false },
    ] : [])
    assert.equal(losses[0].id, seat === 'corp' ? hidden.id : undefined)
    assert.equal(losses[1].id, visible.id)
    const announced = summarizeChanges(from, to).rows.filter(row => row.archiveFacedown !== undefined)
    assert.deepEqual(announced.map(row => row.archiveFacedown), seat === 'corp' ? [true, false, false] : [])
    // Older files omit the orientation. Never infer it from the new pile.
    assert.deepEqual(rdLosses({ ...losses[0], facedown: undefined }, seat), [])
  }
  assert.equal(after.runner.events?.[0].kind, 'trash')
  assert.ok(!JSON.stringify(after.runner.events).includes(hidden.id))
})

test('Sabotage follows the chosen duplicate, never a same-title loss from R&D or another trash', () => {
  const [kept, chosen, paid] = ['a', 'b', 'c'].map(uid => ({ uid, id: 'nico_campaign' }))
  const event = { kind: 'sabotage', side: 'corp', hq: 1, rd: 1, ids: [chosen.id, chosen.id] } as const
  const other = { kind: 'trash', side: 'corp', zone: 'hand', uid: paid.uid } as const
  assert.deepEqual(sabotagedHQ([event, other], [kept, chosen, paid], [kept]), [chosen])
  assert.deepEqual(sabotagedHQ([event], [kept, chosen, paid], [kept]), [])
  assert.deepEqual(sabotagedHQ([{ ...event, ids: undefined }], [kept, chosen], [kept]), [])
})

test('Runner replays preserve Sprint’s HQ shuffle without linking either card to R&D', async () => {
  const sprint = face('sprint')
  const action = { kind: 'play', key: 'play-sprint-01', ...sprint } as const
  const before = position('runner', [{ kind: 'play', ...sprint, action, side: 'corp', zone: 'hand', at: 1 }])
  before.corp.hand = [{ uid: 'hidden-0' }, { uid: 'hidden-1' }]
  const after = position('runner', [...before.events!, {
    kind: 'shuffle', side: 'corp', source: sprint.id, from: 'hand', count: 2, at: 2, action,
    cause: { kind: 'card', ...sprint, playEvent: 1 },
  }])
  after.corp.deck = 2
  const replay = async () => {
    const [, view] = await replayViews('runner', [before, after])
    return view.events!.find(e => e.kind === 'shuffle')!
  }
  const shuffle = await replay()
  const played = before.events!.find(e => e.kind === 'play' && e.id === sprint.id)!
  assert.equal(played.action?.uid, sprint.uid)
  assert.deepEqual(shuffle, { kind: 'shuffle', side: 'corp', source: sprint.id, from: 'hand', count: 2, at: shuffle.at,
    action: played.action, cause: { kind: 'card', id: sprint.id, uid: sprint.uid, playEvent: eventNumber(before, played) } })
  after.events = after.events!.map(e => e.kind === 'shuffle' ? { kind: e.kind, side: e.side, at: e.at } : e)
  assert.deepEqual(await replay(), { kind: 'shuffle', side: 'corp', at: shuffle.at })
})

test('F2P replays follow the bounced program to its new grip slot even with an identical copy in hand', async () => {
  const uid = 'installed', program = face('conduit', 'returned'), twin = face('conduit', 'in-grip')
  const before = position('runner')
  before.rig = [face('conduit', uid)]
  before.runner.hand = [twin]
  const bounced = { kind: 'return', side: 'runner', uid, destination: 'hand', source: 'f2p', id: 'conduit', at: 1 } as const
  const after = position('runner', [{ ...bounced, handUid: program.uid }])
  after.runner.hand = [twin, program]
  const [, view] = await replayViews('runner', [before, after])
  const event = view.events!.find(e => e.kind === 'return')
  assert.equal(event?.source, 'f2p')
  assert.equal(event?.uid, uid)
  assert.equal(event?.handUid, program.uid)
  assert.notEqual(event?.handUid, twin.uid)
  const [, other] = await replayViews('corp', [position('corp'), position('corp', [bounced])])
  assert.equal(other.events!.find(e => e.kind === 'return')?.handUid, undefined)
})

test('Mutual Favor replays separate the search shuffle from the card added to the grip', async () => {
  const found = face('cleaver', 'drawn')
  for (const side of ['runner', 'corp'] as const) {
    const before = position(side)
    before.runner.hand = [side === 'runner' ? face('cleaver', 'in-grip') : { uid: 'hidden-0' }]
    const after = position(side, [
      { kind: 'shuffle', side: 'runner', source: 'mutual_favor', at: 1 },
      { kind: 'reveal', side: 'runner', ids: ['cleaver'], source: 'mutual_favor', from: 'deck', at: 2 },
      { kind: 'transfer', side: 'runner', from: 'deck', destination: 'hand', source: 'mutual_favor',
        ...(side === 'runner' && { handUid: found.uid }), revealed: true, revealAt: 2, revealEvent: 2, at: 2, offset: 1 },
    ])
    after.runner.hand = [...before.runner.hand, side === 'runner' ? found : { uid: 'hidden-1' }]
    const [a, b] = await replayViews(side, [before, after])
    const events = boardEvents(a, b)
    assert.equal(events.filter(e => e.kind === 'shuffle').length, 1)
    const { transfers: moves, reveals } = zoneMoves(events, a, b)
    assert.equal(reveals.length, 1)
    assert.equal(reveals[0].move, moves[0])
    assert.equal(reveals[0].id, 'cleaver')
    assert.equal(moves.length, 1)
    assert.equal(moves[0].from, 'deck')
    assert.equal(moves[0].destination, 'hand')
    assert.equal(moves[0].handUid, side === 'runner' ? found.uid : undefined)
  }
})

test('Earlier reveal logs remain readable without synthesizing public cards from a private peek', async () => {
  const recordingBeforeReveals = flatline('runner')
  const view = recordingBeforeReveals.views[1]
  view.events = [{ kind: 'reveal', side: 'runner', at: view.logCount! }]
  const { tape } = await importReplay(json(recordingBeforeReveals))
  const [a, b] = tape.views
  assert.deepEqual(b.events, view.events)
  assert.deepEqual(zoneMoves(boardEvents(a, b), a, b).reveals, [])
  view.events = [{ kind: 'reveal', side: 'runner', at: view.logCount!, ids: ['not-a-card'] }]
  await assert.rejects(importReplay(json(recordingBeforeReveals)), /move 1/)
  view.events = [{ kind: 'look', side: 'corp', deck: 'corp', at: view.logCount!, ids: ['hedge_fund'] }]
  await assert.rejects(importReplay(json(recordingBeforeReveals)), /move 1/)
})

test('Ezam swaps two slots on the same server without revealing the other ice in a Runner replay', async () => {
  const ezam = { ...face('ezam'), rezzed: true }, hidden = { uid: 'unknown-ice', counters: { advancement: 2 } }
  const before = position('runner')
  before.servers[0].ice = [ezam, hidden]
  const after = position('runner', [
    { kind: 'effect', type: 'board', at: 1, cause: { kind: 'card', id: ezam.id, uid: ezam.uid } },
    { kind: 'iceSwap', side: 'corp', first: ezam.uid, second: hidden.uid, at: 2, cause: { kind: 'rule', rule: 'setup' } },
  ])
  after.corp.clicks = 2
  after.servers[0].ice = [hidden, ezam]
  const [a, b] = await replayViews('runner', [before, after])
  const ice = b.servers.find(s => s.id === 'rd')!.ice
  assert.equal(b.corp.clicks, 2)
  assert.deepEqual(ice.map(f => f.uid), [hidden.uid, ezam.uid])
  assert.equal(ice[0].counters?.advancement, 2)
  assert.equal(ice[0].id, undefined)
  assert.deepEqual(boardEvents(a, b), [
    { kind: 'effect', type: 'board', at: b.logCount! - 1, cause: { kind: 'card', id: ezam.id, uid: ezam.uid } },
    { kind: 'iceSwap', side: 'corp', first: ezam.uid, second: hidden.uid, at: b.logCount, cause: { kind: 'rule', rule: 'setup' } },
  ])
})

test('AirbladeX replays distinguish an interrupted encounter from later damage prevention on the same ice', async () => {
  const shield = face('airbladex_jsrf_ed')
  for (const seat of ['runner', 'corp'] as const) {
    const interrupt: BoardEvent = { kind: 'prevent', side: 'runner', ...shield, effect: 'Prevented encounter ability on Saisentan',
      intercept: 'encounter', at: 1 }
    const damage: BoardEvent = { kind: 'prevent', side: 'runner', ...shield, effect: 'No hit · Prevented 1 net damage',
      damage: { type: 'net', prevented: 1, remaining: 0 }, at: 2 }
    const before = position(seat), encounter = position(seat, [interrupt])
    before.rig = encounter.rig = [shield]
    const after = position(seat, [interrupt, damage, { ...damage, at: 3 }, { kind: 'run', side: 'corp', at: 4 }])
    after.runner.discard = [shield]
    const row = { label: 'Do 1 net damage.', status: 'fired' } as const
    const prevented = { ...row, prevented: [{ kind: 'damage' as const, type: 'net' as const, amount: 1, source: shield.id }] }
    after.cascades = [{ seq: 1, ice: face('saisentan'), complete: true, owner: 4, event: 4,
      rows: [prevented, prevented, { ...row, effects: [{ kind: 'damage', type: 'net', amount: 1 }] }] }]
    const [a, b, c] = await replayViews(seat, [before, encounter, after],
      ['Approach', 'Prevent encounter', 'Resolve ice'],
    )
    assert.ok(boardEvents(a, b).some(e => e.kind === 'prevent' && e.intercept === 'encounter'))
    assert.equal(b.cascades, undefined)
    assert.ok(!boardEvents(b, c).some(e => e.kind === 'prevent' && e.intercept))
    assert.deepEqual(boardEvents(b, c).filter(e => e.kind === 'prevent').map(e => e.damage), [
      { type: 'net', prevented: 1, remaining: 0 }, { type: 'net', prevented: 1, remaining: 0 },
    ])
    const rows = c.cascades![0].rows
    assert.equal(c.cascades![0].owner, 4)
    assert.equal(c.runner.discard[0].uid, shield.uid)
    const blocked = [{ kind: 'damage', source: shield.id, type: 'net', amount: 1 }]
    assert.deepEqual(rows.map(r => r.prevented), [blocked, blocked, undefined])
    assert.deepEqual(rows.map(r => r.effects), [undefined, undefined, [{ kind: 'damage', type: 'net', amount: 1 }]])
  }
})

test('Replay receipts retain event owners in that perspective without caption links', async () => {
  const ice = face('tithe')
  const action = { kind: 'subroutine', key: 'tithe-credit01', ...ice } as const
  const before = position('runner')
  const after = position('runner', [
    { kind: 'run', side: 'corp', action, at: 1, cause: { kind: 'card', ...ice } },
    { kind: 'effect', type: 'gain', at: 2, action, cause: { kind: 'event', event: 1 } },
  ], ['Tithe · Gain 1[credit].', 'Corp gains 1 credit · Tithe'])
  after.receipts = true
  after.corp.credits = 6
  after.cascades = [{ seq: 1, ice, complete: true, event: 1, owner: 1, action,
    rows: [{ label: 'Gain 1[credit].', status: 'fired', effects: [{ kind: 'credits', side: 'corp', before: 5, after: 6 }] }] }]
  after.resources = [{ side: 'corp', kind: 'credits', amount: 1, cause: { kind: 'event', event: 2 },
    action, owner: 2, source: 'Tithe', sourceId: ice.id, sourceUid: ice.uid }]
  const file = recording('runner', [before, after])
  const cascade = after.cascades![0], gain = after.resources!.find(r => r.amount === 1)!
  const parsed = (await importReplay(json(file))).tape.views[1]
  assert.equal(parsed.receipts, true)
  assert.equal(parsed.cascades![0].owner, after.logCount! - 1)
  assert.equal(parsed.resources!.find(r => r.amount === 1)?.owner, after.logCount)
  for (const item of [cascade, gain]) {
    const original = item.owner
    for (const owner of [0, after.logCount! + 1]) {
      item.owner = owner
      await assert.rejects(importReplay(json(file)), /Invalid position/)
    }
    Object.assign(item, { owner: original })
  }
  delete cascade.owner
  delete gain.owner
  const eventsOnly = (await importReplay(json(file))).tape.views[1]
  assert.ok(cascade.event && gain.cause?.kind === 'event')
  assert.equal(eventsOnly.cascades![0].event, cascade.event)
  assert.deepEqual(eventsOnly.resources!.find(r => r.amount === 1)?.cause, gain.cause)
  delete cascade.event
  delete gain.cause
  await assert.rejects(importReplay(json(file)), /Invalid position/)
  delete after.receipts
  assert.equal((await importReplay(json(file))).tape.views[1].cascades![0].owner, undefined)
})

test('Beatriz replays keep the HQ success and publish the R&D total only once WAKE resolves', async () => {
  const route = { server: 'hq', target: 'rd', source: face('beatriz_friere_gonzalez') }
  for (const seat of ['runner', 'corp'] as const) {
    const before = position(seat)
    before.run = { server: 'hq', phase: 'approach-server', position: 0 }
    const successEvents: BoardEvent[] = [
      { kind: 'successfulRun', remote: false, outcome: { kind: 'success', server: 'hq', iceAhead: 0 }, at: 1 },
      { kind: 'run', side: 'runner', replacement: route, at: 2 },
    ]
    const offer = position(seat, successEvents)
    offer.run = { ...before.run, phase: 'breach', replacement: route }
    const cardsAccessed = ['hedge_fund', 'palisade'].map((id, i) => ({ id, from: 'rd', index: i + 1, total: 3 }))
    const revealed = cardsAccessed.map((access, i) => {
      const events: BoardEvent[] = seat === 'corp' ? [] : cardsAccessed.slice(0, i + 1).map((entry, index) =>
        ({ kind: 'run', side: 'runner', at: index + 3, access: entry }))
      const v = position(seat, [...successEvents, ...events])
      v.run = { ...offer.run!, replacement: { ...route, total: 3 } }
      if (seat === 'runner') v.accessing = access
      return v
    })
    const [approach, pending, one, two] = await replayViews(seat, [before, offer, ...revealed],
      ['Approach HQ', 'Offer WAKE', 'Spend 1', 'Leave card'],
    )
    const success = boardEvents(approach, pending)
    assert.ok(success.some(e => e.kind === 'successfulRun' && e.outcome?.server === 'hq'))
    assert.deepEqual(success.flatMap(e => e.kind === 'run' && e.replacement ? [e.replacement] : []), [route])
    assert.deepEqual(pending.run?.replacement, route)
    for (const view of [one, two]) {
      assert.equal(view.run?.server, 'hq')
      assert.deepEqual(view.run?.replacement, { ...route, total: 3 })
    }
    const accesses = boardEvents(pending, two)
    assert.ok(!accesses.some(e => e.kind === 'run' && (e.replacement || e.redirect)))
    const expected = seat === 'runner' ? [
      { id: 'hedge_fund', from: 'rd', index: 1, total: 3 },
      { id: 'palisade', from: 'rd', index: 2, total: 3 },
    ] : []
    assert.deepEqual([one, two].flatMap(v => v.accessing ?? []), expected)
    assert.deepEqual(accesses.flatMap(e => e.kind === 'run' && e.access ? [e.access] : []), expected)
  }
})

test('Maintenance Access replays retain the redirect past ice even when the empty HQ breach ends immediately', async () => {
  const opening = position('runner')
  opening.run = { server: 'archives', position: 0, phase: 'approach-server' }
  const views = [opening, position('runner', [
    { kind: 'run', side: 'runner', at: 1, redirect: { from: 'archives', fromIceAhead: 0, server: 'hq', iceAhead: 0 } },
    { kind: 'successfulRun', remote: false, outcome: { kind: 'success', server: 'hq', iceAhead: 0 }, at: 2 },
  ])]
  const [before, after] = await replayViews('runner', views)
  assert.equal(before.run?.server, 'archives')
  assert.equal(after.run, undefined)
  const events = boardEvents(before, after)
  assert.deepEqual(events.flatMap(e => e.kind === 'run' && e.redirect ? [e.redirect] : []),
    [{ from: 'archives', fromIceAhead: 0, server: 'hq', iceAhead: 0 }])
  assert.ok(events.some(e => e.kind === 'successfulRun' && e.outcome?.server === 'hq'))
})

test('S-Dobrado replays show the bypass even when the run starts and passes ice in one decision', async () => {
  const ice = face('palisade'), event = face('s_dobrado')
  const action = { kind: 'play', key: 'bypass-play-01', ...event } as const
  const opening = position('runner')
  opening.servers = [{ id: 'hq', label: 'HQ', ice: [{ ...ice, rezzed: true }], root: [] }]
  const passed = position('runner', [
    { kind: 'run', side: 'runner', at: 1, action, start: { server: 'hq', sourceId: event.id, sourceUid: event.uid } },
    { kind: 'run', side: 'runner', at: 2, action, bypass: true },
  ], ['Runner runs HQ · S-Dobrado', 'Bypassed Palisade · S-Dobrado'])
  passed.servers = opening.servers
  passed.run = { server: 'hq', phase: 'movement', position: 1, ice: ice.uid,
    traversal: { iceAhead: 0, reached: false, bypassed: ice.uid } }
  passed.runner.other = [{ ...event, otherZone: 'resolving', runLimits: [
    { label: 'First ice bypass', used: true }, { label: 'Second ice bypass', used: false }] }]
  const views = [opening, passed]
  const [before, after] = await replayViews('runner', views)
  assert.equal(before.run, undefined)
  assert.equal(after.run?.traversal?.bypassed, ice.uid)
  assert.deepEqual(after.runner.other.find(c => c.uid === event.uid)?.runLimits?.map(l => l.used), [true, false])
  const { rows } = summarizeChanges(before, after)
  assert.ok(rows.some(row => row.label === 'Bypassed Palisade · S-Dobrado'))
})

test('Replays attribute purge losses separately to ice and its hosted program, even on a shared socket', async () => {
  const ice = face('palisade'), bot = face('botulus'), gun = { ...face('revolver'), counters: { power: 6 } }
  const before = position('runner')
  before.rig = [gun]
  before.servers[0].ice = [{ ...ice, rezzed: true, counters: { virus: 2 },
    hosted: [{ ...bot, hostedSide: 'runner', hostedState: 'installed', counters: { virus: 3 } }] }]
  const after = position('runner', [{ kind: 'purge', side: 'corp', removed: [{ uid: ice.uid, amount: 2 },
    { uid: bot.uid, amount: 3 }], clickCost: 3, at: 1 }])
  after.rig = [gun]
  after.servers[0].ice = [{ ...ice, rezzed: true, hosted: [{ ...bot, hostedSide: 'runner', hostedState: 'installed' }] }]
  const replay = async () => {
    const [a, b] = await replayViews('runner', [before, after])
    return summarizeChanges(a, b).targets
  }
  const targets = await replay()
  assert.deepEqual(targets.find(t => t.purge)?.purge, [{ uid: ice.uid, amount: 2 }, { uid: bot.uid, amount: 3 }])
  assert.equal(targets.filter(t => t.swept).length, 2)
  assert.equal(after.rig[0].counters?.power, 6)
  after.events = after.events!.map(e => e.kind === 'purge' ? { ...e, removed: undefined } : e)
  delete after.statChanges
  const legacy = await replay()
  assert.ok(legacy.some(t => t.target === 'purge'))
  assert.ok(!legacy.some(t => t.swept))
  assert.deepEqual(legacy.find(t => t.uid === ice.uid && !t.hosted)?.counters, [{ kind: 'virus', amount: -2 }])
})

test('Replay receipts follow the played card across title changes without guessing a legacy payment source', async () => {
  const hedge = face('hedge_fund')
  const action = { kind: 'play', key: 'play-hedge-001', ...hedge } as const
  const cause = { kind: 'card', ...hedge, playEvent: 1 } as const
  const before = position('runner')
  const after = position('runner', [
    { kind: 'play', action, side: 'corp', ...hedge, zone: 'hand', clickCost: 1, at: 1, cause: { kind: 'rule', rule: 'play' } },
    { kind: 'effect', type: 'gain', at: 2, cause, action },
    { kind: 'resolve', side: 'corp', ...hedge, destination: 'discard', ownerEvent: 1, cause, action, at: 2, offset: 1 },
  ], ['Corp plays Hedge Fund', 'Corp gains 9 credits · Hedge Fund'])
  after.corp.discard = [hedge]
  after.corp.credits = 9
  after.receipts = true
  after.resources = [-5, 9].map((amount, i) => ({ side: 'corp', kind: 'credits', amount, cause: { kind: 'event', event: i + 1 },
    action, owner: i + 1, source: 'Hedge Fund', sourceId: hedge.id, ...(i === 0 && { reason: 'paid' as const }) }))
  const rows = async () => {
    const [a, b] = await replayViews('runner', [before, after], ['Opening deal', 'corp decision'])
    return summarizeChanges(a, b).rows
  }
  for (const receipt of after.resources!) {
    delete receipt.sourceMessage
    receipt.source = 'Previous printing'
  }
  const renamed = await rows()
  assert.equal(renamed.length, 2)
  assert.equal(renamed[0].label, 'Previous printing')
  assert.equal(renamed[0].destination, 'discard')
  assert.deepEqual(renamed.map(r => [r.logAt, ...r.deltas.map(d => d.amount)]),
    [[after.logCount! - 1, -5], [after.logCount, 9]])

  delete after.receipts

  for (const receipt of after.resources!) {
    delete receipt.sourceId
    delete receipt.owner
    delete receipt.cause
    delete receipt.action
    receipt.source = 'Hedge Fund'
  }
  const legacy = await rows()
  assert.deepEqual(legacy.flatMap(r => r.deltas.map(d => d.amount)), [-5, 9])
  assert.deepEqual(legacy.find(r => r.destination === 'discard')?.deltas, [])
})

test('A replay preserves an identity return from Archives without linking the facedown card to its new HQ handle', async () => {
  const id = face('haas_bioroid_precision_design')
  const pending = position('runner')
  pending.corp.discard = [{ uid: 'archive', facedown: true }]
  const next = position('runner', [{ kind: 'recover', side: 'corp', source: id.id, at: 1 }],
    ['Haas-Bioroid: Precision Design · Returned a facedown card from Archives to HQ'])
  next.corp.hand = [{ uid: 'hidden-0' }]
  for (const v of [pending, next]) {
    v.corp.identity = id
    v.runner.identity = face('virtual_intelligence_p_i_you_can_call_me_vic')
    v.runner.identityAbility = { caption: 'Draw 1 · −1 tag', clickCost: 1, creditCost: 1 }
  }
  const tape = recording('runner', [pending, next], ['Score', 'Return'])
  const result = (await importReplay(json(tape))).tape
  const move = result.views[1].events!.find(e => e.kind === 'recover')!
  assert.equal(move.source, id.id)
  assert.equal('uid' in move || 'id' in move, false)
  const entry = result.views[1].logMessages!.at(-1)!
  assert.equal(entry.raw, 'Haas-Bioroid: Precision Design · Returned a facedown card from Archives to HQ')
  assert.ok(!JSON.stringify(entry).includes('Hedge Fund'))
  assert.ok(result.views[1].runner.identityAbility)
  assert.deepEqual(result.views[1].corp.identityAbility, undefined)
})

test('JSON and gzip downloads preserve the recorded perspective, damage and both seats’ card cosmetics across rules changes', async () => {
  assert.equal(replayOptions.formatVersion, playbackVersion)
  for (const p of ['corp', 'runner', 'omni'] as const) {
    const cardAnimations = { corp: { hedge_fund: 'Vault lock' }, runner: { sure_gamble: 'Chip toss' } }
    const raw = JSON.stringify({
      ...flatline(p), cardAnimations, decisionMessages: [msg('Opening deal'), joinMessages([msg('corp'), msg('Fire subroutines')])],
    })
    const previous = await openReplay({ encoding: 'gzip', data: gzipSync(raw).toString('base64') })
    assert.equal(previous.gzip, undefined)
    const v2 = JSON.stringify(compactTape(previous.tape))
    const older = await openReplay({ encoding: 'gzip', data: gzipSync(v2).toString('base64') })
    assert.equal(older.gzip, undefined)
    assert.deepEqual(older.tape, previous.tape)
    const current = await replayJSON(older.tape).text()
    const { tape, gzip } = await openReplay({ encoding: 'gzip', data: gzipSync(current).toString('base64') })
    assert.ok(gzip)
    assert.deepEqual((await openReplay(JSON.parse(current))).tape, tape)
    for (const file of [replayJSON(tape), await gzip()]) {
      const { tape: restored } = await importReplay(file)
      assert.deepEqual(restored, tape)
      assert.deepEqual(restored.cardBacks, previous.tape.cardBacks)
      assert.deepEqual(restored.cardAnimations, cardAnimations)
      assert.equal(restored.perspective, p)
      assert.deepEqual(restored.views[1].flatline, previous.tape.views[1].flatline)
      assert.equal(restored.views[1].flatline?.kind, 'damage')
      assert.equal(!!restored.views[0].corp.deckOrder, p === 'omni')
    }
  }
})

test('Replay printings follow revealed cards across the branch without publishing either hidden hand', async () => {
  const printings = { hedge_fund: '01110', matryoshka: '33094/5', ice_wall: '01103',
    enigma: '01111', diesel: '01034', sure_gamble: '01110', unknown: 'https://example.org/picture' }
  for (const perspective of ['corp', 'runner', 'omni'] as const) {
    const expected = { ice_wall: '01103', enigma: '01111', ...(perspective !== 'runner' && { hedge_fund: '01110' }),
      ...(perspective !== 'corp' && { matryoshka: '33094/5' }) }
    const opening = position(perspective)
    opening.corp.hand = [perspective === 'runner' ? { uid: 'hidden-0' } : face('hedge_fund')]
    opening.runner.hand = [perspective === 'corp' ? { uid: 'hidden-0' } : face('matryoshka')]
    opening.servers[0].ice = [perspective === 'runner' ? { uid: 'ice' } : face('ice_wall', 'ice')]
    const rezzed = structuredClone(opening)
    rezzed.archivesRevealed = [{ uid: 'gone', id: 'enigma' }]
    rezzed.servers[0].ice = [{ ...face('ice_wall', 'ice'), rezzed: true }]
    const source = recording(perspective, [opening, rezzed])
    const legacy = (await importReplay(json(source))).tape
    assert.equal(legacy.printings, undefined)
    const file = JSON.parse(await replayJSON({ ...legacy, printings }).text())
    assert.deepEqual(file.printings, expected)
    for (const format of [source, compactTape(legacy), file]) {
      const { tape } = await importReplay(json({ ...format, printings }))
      assert.deepEqual(tape.printings, expected)
      assert.deepEqual(JSON.parse(await replayJSON(tape).text()).printings, expected)
      // Ice Wall is visible here, but a different design's code isn't valid.
      const invalid = await importReplay(json({ ...format, printings: { ice_wall: '01050' } }))
      assert.equal(invalid.tape.printings, undefined)
    }
    const { gzip } = await openReplay({ encoding: 'gzip', data: gzipSync(JSON.stringify({ ...file, printings })).toString('base64') })
    assert.deepEqual(JSON.parse(await expandReplay(await gzip!())).printings, expected)
    if (perspective === 'runner') {
      file.steps.pop() // Earlier branch, before the ice was rezzed.
      assert.deepEqual((await openReplay(file)).tape.printings, { matryoshka: '33094/5' })
    }
  }
})

test('Imported raid replays preserve the edition and the moment a push starts the deadline', async () => {
  const tape = flatline('runner')
  const raid = { edition: 10, job: 'lab' as const, progress: 2, targets: ['remote1'], pushing: false, bonus: false, intel: [] }
  tape.views[0].heist = raid
  tape.views[1].heist = { ...raid, pushing: true, pushDeadline: 6 }
  const restored = (await importReplay(json(tape))).tape
  assert.equal(restored.views[0].heist!.edition, 10)
  assert.equal(restored.views[0].heist!.pushDeadline, undefined)
  assert.equal(restored.views[1].heist!.pushDeadline, 6)
  tape.views[1].heist.pushDeadline = -1
  await assert.rejects(importReplay(json(tape)), /move 1/)
})

test('Legacy files upgrade without re-exporting extra data or the original compressed bytes', async () => {
  const tape = flatline('runner')
  const raw = JSON.stringify({ ...tape, formatVersion: undefined, cardBacks: undefined, seed: 'private' })
  const file = await importReplay(new Blob([new Uint8Array(gzipSync(raw))]))
  assert.equal(file.tape.formatVersion, replayFormatVersion)
  assert.equal(file.tape.version, tape.version)
  assert.equal(file.gzip, undefined)
  assert.equal('seed' in file.tape, false)
  assert.deepEqual((await importReplay(json(file.tape))).tape, file.tape)
})

test('An install preview preserves the printed name of the card being replaced', async () => {
  const opening = position('corp')
  opening.servers.push({ id: 'remote1', label: 'Server 1', ice: [], root: [face('prana_condenser')] })
  opening.actions = [{ key: 'replace', kind: 'choice', label: 'Install Nico Campaign', server: 'remote1',
    id: 'nico_campaign', replaces: ['Prana Condenser'] }]
  const { tape } = await importReplay(json({
    version: 'earlier-rules', branch: 0, perspective: 'corp', views: [opening], decisions: ['Install'],
  }))
  assert.deepEqual(tape.views[0].actions.find(a => a.server === 'remote1')?.replaces, ['Prana Condenser'])
})

test('Reject unsupported versions, mislabeled perspectives and invalid board data before playback', async () => {
  const tape = flatline('corp')
  await assert.rejects(importReplay(json({ ...tape, formatVersion: playbackVersion + 1 })), ReplayReadError)
  await assert.rejects(importReplay(json({ ...tape, decisions: [] })), /positions or decisions/)
  await assert.rejects(importReplay(json({ ...tape, perspective: 'runner' })),
    e => e instanceof Error && !(e instanceof ReplayReadError) && /perspective/.test(e.message))
  tape.views[1].runner.deckOrder = []
  await assert.rejects(importReplay(json(tape)), /perspective/)
  delete tape.views[1].runner.deckOrder
  tape.views[1].runner.clicks = 1_000_000
  await assert.rejects(importReplay(json(tape)), /move 1/)
  tape.views[1].runner.clicks = 0
  tape.views[1].corp.identity.id = 'unknown-card'
  await assert.rejects(importReplay(json(tape)), e => e instanceof ReplayReadError && /unavailable card/.test(e.message))
})

test('Bound both file size and expanded gzip size before parsing boards', async () => {
  const large = new Uint8Array(maxReplayBytes + 1)
  await assert.rejects(importReplay(new Blob([large])), /32 MiB/)
  await assert.rejects(importReplay(new Blob([new Uint8Array(gzipSync(large, { level: 1 }))])), /32 MiB/)
  await assert.rejects(importReplay(new Blob([new Uint8Array([0x1f, 0x8b])])), /incomplete/)
})

test('A small replay cannot expand into an unbounded series of large positions', async () => {
  const { tape } = await importReplay(json(flatline('runner')))
  const file = JSON.parse(await replayJSON(tape).text())
  const opening = file.steps[0]
  // Each position is just over one MiB in UTF-8, but would count as
  // less than half that if the budget charged JavaScript string length.
  opening.board.logMessages = Array(43).fill({ kind: 'other', message: msg('牌'.repeat(8192)) })
  file.steps = [opening, ...Array(32).fill({ board: {}, move: { kind: 'private', actor: 'corp' } })]
  const download = json(file)
  assert.ok(download.size < maxReplayBytes / 16)
  await assert.rejects(importReplay(download), /32 MiB/)
})

test('old replies and files promote only visible text and cannot re-export stale bytes or forged captions', async () => {
  const tape = flatline('corp')
  const v = tape.views[0]
  v.decision = 'corp'
  v.actions = [{ key: '1', kind: 'keep', label: 'Keep' }]
  v.prompt = 'Keep or mulligan?'
  v.pickHint = 'Choose a card'
  v.effectChoices = { step: 1, rows: [{ mode: '1', label: 'Draw 1 card', taken: 0 }] }
  v.log = ['Turn 1 · corp', 'Unpublished retired rule xyzzy']
  delete v.logMessages
  delete v.promptMessage
  delete v.pickHintMessage
  const raw = JSON.stringify(tape)
  const reply = await openReplay({ encoding: 'gzip', data: gzipSync(raw).toString('base64') })
  assert.equal(reply.gzip, undefined)
  const promoted = (await importReplay(json(tape))).tape
  assert.deepEqual(promoted, reply.tape)
  assert.deepEqual(promoted.decisionMessages!.map(english), tape.decisions)
  assert.equal(promoted.decisionMessages![1].key, '@join')
  const view = promoted.views[0]
  assert.equal(english(view.actions[0].labelMessage!), 'Keep')
  assert.equal(english(view.promptMessage!), v.prompt)
  assert.equal(english(view.pickHintMessage!), v.pickHint)
  assert.equal(english(view.effectChoices!.rows[0].labelMessage!), 'Draw 1 card')
  assert.deepEqual(view.log, ['Turn 1 · Corp', v.log[1]])
  assert.deepEqual(view.logMessages!.map(m => m.raw), view.log)
  const download = replayJSON(promoted)
  const compact = JSON.parse(await download.text())
  assert.equal(compact.formatVersion, playbackVersion)
  assert.ok(!('decisions' in compact || 'decisionMessages' in compact || 'views' in compact))
  const saved = compact.steps[0].board
  assert.ok(!('prompt' in saved || 'promptMessage' in saved || 'pickHint' in saved || 'log' in saved))
  assert.ok(!('actions' in saved || 'effectChoices' in saved))
  assert.ok(saved.logMessages.every((line: object) => !('raw' in line)))
  assert.equal(saved.logMessages[1].message.key, '@legacy')
  const restored = await importReplay(download)
  assert.deepEqual(restored.tape.views[0].logMessages, promoted.views[0].logMessages)
  assert.deepEqual(restored.tape.views[0].actions, [])
  assert.deepEqual(JSON.parse(await replayJSON(restored.tape).text()), compact)

  const invalid = async (change: (copy: Tape) => void) => {
    const copy = structuredClone(promoted)
    change(copy)
    await assert.rejects(importReplay(json(copy)), /move 0|positions or decisions/)
  }
  await invalid(t => { t.decisionMessages!.pop() })
  await invalid(t => { t.decisionMessages![1] = msg('Opening deal') })
  await invalid(t => { t.views[0].actions[0].labelMessage = msg('Mulligan') })
  await invalid(t => { t.views[0].logMessages!.reverse() })
  const newer = structuredClone(promoted)
  Object.assign(newer.views[0].logMessages![0], { secret: 'do not export' })
  Object.assign(newer.views[0].promptMessage!, { secret: 'do not export' })
  assert.deepEqual((await importReplay(json(newer))).tape, promoted)
})

test('Compact imports bound the board before regeneration and validate each restored caption', async () => {
  const { tape } = await importReplay(json(flatline('corp')))
  const compact = JSON.parse(JSON.stringify(compactTape(tape)))
  assert.equal(compact.formatVersion, compactReplayVersion)
  const [first] = compact.views
  const bad = (change: object) => assert.rejects(importReplay(json({
    ...compact, views: [{ ...first, ...change }, compact.views[1]],
  })), /move 0/)
  await bad({ actions: [{ kind: 'keep', key: '1' }] })
  await bad({ promptMessage: msg('x'.repeat(8193)) })
  await bad({ promptMessage: msg('Draw {0} cards') })
  await bad({ logMessages: [{ kind: 'other', message: msg('Credit'), raw: 'Text' }] })
  await bad({ logMessages: [{ kind: 'other', message: msg('Credit'), variant: 'unknown' }] })
  let deep: object = { uid: 'card' }
  for (let i = 0; i < 40; i++) deep = { uid: 'card', hosted: [deep] }
  await bad({ rig: [deep] })
  await assert.rejects(importReplay(json({ ...compact, decisionMessages: [] })), /positions or decisions/)
  await assert.rejects(importReplay(json({ ...compact, decisionMessages: [msg('Missing {0}'), msg('Turn')] })), /positions or decisions/)
  await assert.rejects(importReplay(json({ ...compact, decisions: tape.decisions })), /header/)
})

test('A report cursor, resolved link and finished seat stats travel with the reply and never enter the portable recording', async () => {
  const legacy = flatline('corp')
  const { tape } = await importReplay(json(legacy))
  const current = JSON.parse(await replayJSON(tape).text())
  const opponentClicks = { basicDraw: 1, basicCredit: 0 }
  for (const format of [legacy, compactTape(tape), current]) {
    const payload = { ...format, reportedMove: 1, opponentClicks }
    const packed = gzipSync(JSON.stringify(payload))
    const reply = await openReplay({ replay: { encoding: 'gzip', data: packed.toString('base64') }, bookmark: 0 })
    assert.equal(reply.reportedMove, 1)
    assert.equal(reply.bookmark, 0)
    assert.deepEqual(reply.opponentClicks, format === current ? opponentClicks : undefined)
    assert.ok(!('reportedMove' in reply.tape || 'opponentClicks' in reply.tape))
    assert.deepEqual(JSON.parse(await replayJSON(reply.tape).text()), current)
    if (format === current) {
      assert.ok(reply.gzip)
      assert.deepEqual(JSON.parse(await expandReplay(await reply.gzip())), current)
    }
    for (const input of [json({ ...payload, bookmark: 0 }), new Blob([new Uint8Array(packed)])]) {
      const file = await importReplay(input)
      assert.equal(file.reportedMove, undefined)
      assert.equal(file.bookmark, undefined)
      assert.equal(file.opponentClicks, undefined)
      assert.ok(!('reportedMove' in file.tape || 'opponentClicks' in file.tape || 'bookmark' in file.tape))
      assert.deepEqual(JSON.parse(await replayJSON(file.tape).text()), current)
    }
  }
  await assert.rejects(openReplay({ ...current, reportedMove: 2 }), /header/)
  await assert.rejects(openReplay({ ...current, opponentClicks: { ...opponentClicks, basicCredit: 1 } }), /header/)
  await assert.rejects(openReplay({ ...current, opponentClicks, perspective: 'omni' }), /header/)
  await assert.rejects(openReplay({ ...current, opponentClicks, steps: current.steps.slice(0, 1) }), /header/)
})

test('Private move times follow visible outcomes even when an unchanged event window is encoded', async () => {
  const opening = position('corp')
  opening.logMessages = []
  const changed = structuredClone(opening)
  changed.runner.credits++
  const tape = recording('corp', [opening, structuredClone(opening), changed, structuredClone(changed)])
  tape.moves = [{ kind: 'opening' }, { kind: 'private', actor: 'runner' }, { kind: 'private', actor: 'runner' },
    { kind: 'pass', actor: 'corp' }]
  tape.recordedAt = [0, 100, 200, 300]
  const current = JSON.parse(await replayJSON(tape).text())
  assert.deepEqual(current.steps[1].board, { events: [] })
  assert.ok(!('recordedAt' in current.steps[1]))
  assert.equal(current.steps[2].recordedAt, 200)
  assert.equal(current.steps[3].recordedAt, 300)
  const old = structuredClone(current)
  old.steps[1].recordedAt = 100
  const packed = gzipSync(JSON.stringify(old))
  for (const file of [await openReplay(old), await importReplay(new Blob([new Uint8Array(packed)]))]) {
    assert.deepEqual(file.tape.recordedAt, [0, null, 200, 300])
    assert.deepEqual(JSON.parse(await replayJSON(file.tape).text()), current)
  }
})

test('A private decision keeps its timestamp when an identical event repeats or the event window empties', async () => {
  const event = { kind: 'draw', side: 'runner', count: 1, at: 1 } as const
  const first = { ...position('corp'), logCount: 1, logMessages: [], eventCount: 1, events: [event] }
  const repeated = { ...first, eventCount: 2 }
  const empty = { ...repeated, events: [] }
  const tape = recording('corp', [first, repeated, empty])
  tape.moves = [{ kind: 'opening' }, { kind: 'private', actor: 'runner' }, { kind: 'private', actor: 'runner' }]
  tape.recordedAt = [null, 100, 200]
  const { tape: reopened } = await importReplay(replayJSON(tape))
  assert.deepEqual(reopened.recordedAt, [null, 100, 200])
  assert.deepEqual(reopened.views.map(v => v.events?.length), [1, 1, 0])
  assert.deepEqual(reopened.views.map(v => v.eventCount), [1, 2, 2])
})

test('future replay metadata is ignored by both readers and absent from JSON and gzip downloads', async () => {
  const { tape } = await importReplay(json(flatline('corp')))
  tape.moves = [{ kind: 'opening' }, { kind: 'select', actor: 'corp', targets: [{ id: 'karuna' }, { hidden: true }] }]
  const slot = { key: '@card', args: { 0: 'Karunā', id: 'karuna' } }
  const message = msg('Play {0}', slot)
  tape.views[0].log = [english(message)]
  tape.views[0].logMessages = [{ kind: 'other', raw: english(message), message }]
  tape.cardAnimations = { runner: { sure_gamble: 'High cards' } }
  const file = JSON.parse(await replayJSON(tape).text())
  const newer = structuredClone(file)
  newer.cardAnimations.corp = { hedge_fund: 'High cards' }
  newer.cardAnimations.runner.hedge_fund = 'https://example.org/unknown'
  const [opening, step] = newer.steps
  const saved = opening.board.logMessages[0]
  for (const field of [newer, newer.cardBacks, newer.cardAnimations, newer.cardAnimations.runner, opening, opening.board.corp.identity, step.move,
    ...step.move.targets, saved, saved.message, saved.message.args[0], saved.message.args[0].args])
    field.futureDetail = { secret: 'private' }
  const bytes = gzipSync(JSON.stringify(newer))
  const received = await openReplay({ encoding: 'gzip', data: bytes.toString('base64') })
  assert.deepEqual(JSON.parse(await expandReplay(await received.gzip!())), file)
  for (const restored of [received, await importReplay(json(newer))]) {
    assert.ok(!JSON.stringify(restored.tape).includes('futureDetail'))
    assert.deepEqual(JSON.parse(await replayJSON(restored.tape).text()), file)
  }
  for (const move of [
    { ...step.move, kind: 'unrecognized' },
    { ...step.move, kind: 'private' },
    { ...step.move, targets: [{ id: 'karuna', hidden: true }] },
  ]) await assert.rejects(importReplay(json({ ...newer, steps: [opening, { ...step, move }] })))
  for (const invalid of [
    { ...message, args: { 0: slot, extra: 'unexpected argument' } },
    { ...slot, args: { ...slot.args, 1: 'extra title' } },
    { ...slot, args: { ...slot.args, id: 'hedge_fund' } },
  ]) {
    saved.message = invalid
    await assert.rejects(importReplay(json(newer)), /move 0/)
  }
})

test('Playback files validate semantic moves, private perspectives and bounded boards before re-export', async () => {
  const { tape } = await importReplay(json(flatline('runner')))
  tape.moves = [{ kind: 'opening' }, { kind: 'private', actor: 'corp' }]
  const file = JSON.parse(await replayJSON(tape).text())
  assert.deepEqual(file.steps.map((s: { move: unknown }) => s.move), tape.moves)
  const newer = structuredClone(tape)
  Object.assign(newer.views[0], { futureControl: 'private' })
  assert.deepEqual(JSON.parse(await replayJSON(newer).text()), file)
  assert.equal((await openReplay({ ...structuredClone(file), reportedMove: 1 })).reportedMove, 1)
  const imported = structuredClone(file)
  imported.reportedMove = 1
  imported.steps[0].board.runner.unknown = 'private data'
  imported.steps[0].board.futureOverlay = { label: 'newer build' }
  imported.steps[1].board.futureOverlay = { label: 'another move' }
  const fromDisk = await importReplay(new Blob([new Uint8Array(gzipSync(JSON.stringify(imported)))]))
  assert.equal(fromDisk.gzip, undefined)
  assert.equal(fromDisk.reportedMove, undefined)
  for (const view of fromDisk.tape.views) assert.ok(!('futureOverlay' in view))
  assert.deepEqual(JSON.parse(await replayJSON(fromDisk.tape).text()), file)

  const invalid = (move: object, board = file.steps[1].board) =>
    assert.rejects(importReplay(json({ ...file, steps: [file.steps[0], { move, board }] })))
  const { move, board } = file.steps[1]
  await invalid({ ...move, menu: ['1.1'] })
  await invalid({ kind: 'opening' })
  await invalid({ kind: 'legacy', actor: 'corp', message: msg('Hidden card') })
  await invalid(move, { ...board, actions: [] })
  await invalid(move, { ...board, stops: {} })
  await invalid(move, { ...board, constructor: {} })
  await invalid(move, { ...board, eventDrop: -1 })
  for (const change of [{ logDrop: 0 }, { prepared: 'private' }, { corp: undefined }]) {
    const changed = structuredClone(file)
    Object.assign(changed.steps[0].board, change)
    await assert.rejects(importReplay(json(changed)), /move 0/)
  }
  await invalid(move, { ...board, rig: [{ uid: 'selected', selected: true }] })
  await invalid(move, { ...board, runner: { ...board.runner, identityAbility: { caption: 'Live', clickCost: 1, used: false } } })
  await invalid(move, { ...board, corp: { ...board.corp, deckOrder: [] } })
  await invalid(move, { ...board, logMessages: [{ kind: 'other', message: msg('x'.repeat(8193)) }] })
  let deep: object = { uid: 'card' }
  for (let i = 0; i < 40; i++) deep = { uid: 'card', hosted: [deep] }
  await invalid(move, { ...board, rig: [deep] })
})

test('A semantic selection survives changed display wording and menu order in a downloaded replay', async () => {
  const { tape } = await importReplay(json(flatline('corp')))
  const selection: PlaybackMove = {
    kind: 'select', actor: 'corp', purpose: 'trash',
    targets: [{ id: 'hedge_fund' }, { id: 'sure_gamble' }],
  }
  tape.moves = [{ kind: 'opening' }, selection]
  const first = JSON.parse(await replayJSON(tape).text())
  tape.decisions[1] = 'Obsolete description'
  tape.views[0].prompt = 'Obsolete prompt'
  tape.views[0].actions = [
    { kind: 'select', key: '9.0', label: 'Another card' },
    { kind: 'select', key: '9.1', label: 'The first card' },
  ]
  const downloaded = await replayJSON(tape)
  assert.deepEqual(JSON.parse(await downloaded.text()), first)
  const reopened = await importReplay(downloaded)
  assert.deepEqual(reopened.tape.moves?.[1], selection)
  assert.match(reopened.tape.decisions[1], /Hedge Fund.*Sure Gamble/)
  assert.deepEqual(JSON.parse(await replayJSON(reopened.tape).text()), first)
})

test('a resumed recording counts identical events even if no caption changes', async () => {
  const cause = { kind: 'card', id: 'jailbreak', uid: 'event1' } as const
  const line = { kind: 'other', raw: 'Card ability', message: msg('Card ability'), cause } as const
  const draw = { kind: 'draw', side: 'runner', count: 1, source: cause.id, at: 1 } as const
  const old = { ...position('runner'), logCount: 1, log: [line.raw], logMessages: [line],
    eventCount: undefined, events: [draw] }
  const added = { ...draw, at: 2, cause }
  const resumed = { ...old, logCount: 2, log: [], logMessages: [], eventCount: 3, events: [draw, added, added] }
  const repeated = { ...resumed, eventCount: 4, events: [added, added] }
  await assert.rejects(importReplay(json(recording('runner', [repeated, resumed]))), /move 1/)
  const { tape } = await importReplay(json(recording('runner', [old, resumed, repeated], ['Opening deal', 'Draw', 'Draw'])))
  const file = JSON.parse(await replayJSON(tape).text())
  assert.equal(file.steps[0].board.events[0].via, 'card')
  assert.equal(file.steps[1].board.events[0].source, draw.source)
  assert.equal(file.steps[2].board.eventDrop, 2)
  assert.equal(file.steps[2].board.events.length, 1)
  const { tape: restored } = await importReplay(json(file))
  const [a, b, c] = restored.views
  assert.deepEqual(boardEvents(a, b), [added, added])
  assert.deepEqual(boardEvents(b, c), [added])
  assert.deepEqual(JSON.parse(await replayJSON(restored).text()), file)
  for (const eventCount of [null, 2, 3, 5, 1.5]) {
    const invalid = structuredClone(file)
    invalid.steps[2].board.eventCount = eventCount
    await assert.rejects(importReplay(json(invalid)), /move 2/)
  }
})

test('replay import rejects renaming an event or reusing its ID after it leaves the window', async () => {
  const draw = { kind: 'draw', side: 'runner', count: 1, eventId: 'draw_first_copy', at: 1 } as const
  const next = { ...draw, eventId: 'draw_second_copy', at: 2 }
  const first = { ...position('runner'), logCount: 1, log: [], logMessages: [], eventCount: 1, events: [draw] }
  const second = { ...first, logCount: 2, eventCount: 2, events: [next] }
  const renamed = { ...second, events: [{ ...draw, eventId: 'draw_other_copy' }, next] }
  await assert.rejects(importReplay(json(recording('runner', [first, renamed]))), /move 1/)
  const { tape } = await importReplay(json(recording('runner', [first, second])))
  const file = JSON.parse(await replayJSON(tape).text())
  const loaded = await importReplay(json(file))
  assert.deepEqual(loaded.tape.views.map(v => v.events), [[draw], [next]])
  file.steps[1].board.events[0].eventId = draw.eventId
  await assert.rejects(importReplay(json(file)), /move 1/)
})

test('Playback patches preserve earlier boards while rolling the visible log forward', async () => {
  const { tape } = await importReplay(json(flatline('corp')))
  const first = tape.views[0]
  first.focus = first.corp.identity
  const log = (raw: string) => ({ kind: 'other' as const, message: msg(raw), raw })
  first.log = ['Opening deal', 'Keep']
  first.logMessages = first.log.map(log)
  first.logCount = 2
  delete first.eventCount // caption-based recordings also roll their event window
  // The synthetic window replaces the original install and rez lines.
  delete first.boardReceipts
  first.events = [
    { at: 1, kind: 'reveal', side: 'runner', ids: ['sure_gamble'] },
    { at: 2, kind: 'reveal', side: 'corp', ids: ['hedge_fund'] },
  ]
  const second = structuredClone(first)
  delete second.focus
  second.corp.credits++
  second.log = ['Keep', 'Gain 1 credit']
  second.logMessages = second.log.map(log)
  second.logCount = 3
  second.events = [first.events[1], { ...first.events[0], at: 3 }]
  second.servers[0].marked = true
  const third = structuredClone(second)
  third.runner.credits++
  tape.views = [first, second, third]
  tape.moves = [{ kind: 'opening' }, { kind: 'credit', actor: 'corp' }, { kind: 'private', actor: 'runner' }]
  const file = JSON.parse(await replayJSON(tape).text())
  const patch = file.steps[1].board
  assert.deepEqual(patch.corp, { credits: second.corp.credits })
  assert.equal(patch.runner, undefined)
  assert.equal(patch.focus, null)
  assert.equal(patch.logDrop, 1)
  assert.equal(patch.eventDrop, 1)
  assert.deepEqual(patch.events, second.events.slice(1))
  assert.deepEqual(patch.serverChanges, { 0: { marked: true } })
  assert.equal(patch.servers, undefined)
  assert.equal(patch.logMessages.length, 1)
  assert.equal(file.steps[2].board.logMessages, undefined)
  const { tape: restored } = await importReplay(json(file))
  assert.deepEqual(restored.views.map(v => v.log), [first.log, second.log, third.log])
  assert.deepEqual(restored.views.map(v => v.corp.credits), [first.corp.credits, second.corp.credits, third.corp.credits])
  assert.equal(restored.views[0].focus?.id, first.focus.id)
  assert.deepEqual(restored.views.map(v => v.events), [first.events, second.events, third.events])
  assert.deepEqual(restored.views.map(v => v.servers), [first.servers, second.servers, third.servers])
  assert.equal(restored.views[1].focus, undefined)
  assert.deepEqual(JSON.parse(await replayJSON(restored).text()), file)
  for (const change of [{ eventDrop: 3 }, { serverChanges: { 0: { id: 'rd' } } }, { serverChanges: { 500: {} } }]) {
    const malformed = structuredClone(file)
    Object.assign(malformed.steps[1].board, change)
    await assert.rejects(importReplay(json(malformed)))
  }
  for (const invalid of [-1, 1.5, 3]) {
    patch.logDrop = invalid
    await assert.rejects(importReplay(json(file)))
  }
})

test('reopening a promoted replay upgrades reviewed historical captions and logs while keeping literal arguments', async () => {
  const { tape } = await importReplay(json(flatline('corp')))
  const v = tape.views[0]
  v.decision = 'corp'
  v.actions = [{ key: '1', kind: 'keep', label: 'Mulligan', labelMessage: msg('@legacy', 'Mulligan') }]
  v.prompt = 'Player: Mulligan'
  v.promptMessage = msg('Player: {0}', 'Mulligan')
  v.log = ['Mission complete', 'Unknown private label from a previous game']
  v.logMessages = v.log.map(raw => ({ raw, kind: 'other', side: 'corp', message: msg('@legacy', raw) }))
  tape.decisions[1] = 'Mulligan'
  tape.decisionMessages![1] = msg('@legacy', tape.decisions[1])
  const compressed = (value: unknown) => ({ encoding: 'gzip' as const, data: gzipSync(JSON.stringify(value)).toString('base64') })
  const reopened = await openReplay(compressed(tape))
  assert.equal(reopened.gzip, undefined)
  const imported = (await importReplay(json(tape))).tape
  assert.deepEqual(imported, reopened.tape)
  const upgraded = imported.views[0]
  assert.deepEqual(upgraded.actions[0].labelMessage, msg('Mulligan'))
  assert.deepEqual(imported.decisionMessages![1], msg('Mulligan'))
  assert.deepEqual(upgraded.logMessages![0], { ...v.logMessages[0], message: msg('Mission complete') })
  assert.deepEqual(upgraded.logMessages![1], v.logMessages[1])
  assert.deepEqual(upgraded.promptMessage, v.promptMessage)
  const oldCompact = JSON.parse(JSON.stringify(compactTape(tape)))
  const compactReply = await openReplay(compressed(oldCompact))
  assert.equal(compactReply.gzip, undefined)
  assert.deepEqual(compactReply.tape, imported)
  assert.deepEqual((await importReplay(json(oldCompact))).tape, imported)
  const current = JSON.parse(await replayJSON(imported).text())
  assert.equal(current.formatVersion, playbackVersion)
  assert.ok(!('decisions' in current || 'log' in current.steps[0].board || 'actions' in current.steps[0].board))
  assert.ok((await openReplay(compressed(current))).gzip)

  const inconsistent = structuredClone(tape)
  inconsistent.decisions[1] = 'Keep'
  await assert.rejects(importReplay(json(inconsistent)), /positions or decisions/)
})

test('v3 reads recover marked historical plays and logs without rewriting literal slots or changing the actor', async () => {
  const tape = flatline('corp')
  const view = tape.views[0]
  const opaque = msg('@legacy', 'Play Hedge Fund 5₡')
  const nested = msg('Play {0}', msg('@legacy', 'Hedge Fund 5₡'))
  const unknown = msg('@legacy', 'Play an unfamiliar card 5₡')
  const literal = msg('Play {0}', 'Hedge Fund 5₡')
  view.log = ['Mission complete']
  view.logMessages = [{ kind: 'other', raw: view.log[0], message: msg('@legacy', view.log[0]) }]
  tape.moves = [{ kind: 'opening' }, ...[opaque, nested, unknown, literal].map(message =>
    ({ kind: 'legacy', actor: 'corp', message }) as const), { kind: 'private', actor: 'runner' }]
  tape.views = tape.moves.map(() => view)
  const file = JSON.parse(await replayJSON(tape).text())
  const { tape: restored } = await importReplay(json(file))
  const recovered = msg('Play {0}', joinMessages([cardAlias('Hedge Fund'), msg('{0}₡', '5')], ' '))
  for (const i of [1, 2]) {
    assert.equal(restored.decisions[i], 'corp · Play Hedge Fund 5₡')
    assert.deepEqual(restored.moves![i], { kind: 'legacy', actor: 'corp', message: recovered })
  }
  assert.deepEqual(restored.moves!.slice(3), tape.moves.slice(3))
  assert.deepEqual(restored.views[0].logMessages![0].message, msg('Mission complete'))
  const live = (await openReplay(file)).tape
  assert.deepEqual(live.moves, tape.moves)
  assert.deepEqual(live.decisions, restored.decisions)
  assert.equal(live.views[0].logMessages![0].message.key, '@legacy')
  assert.deepEqual((await importReplay(replayJSON(restored))).tape, restored)
})

test('old multi-pick captions use only uniquely named options shown to the acting seat', async () => {
  const file = flatline('corp')
  const own = file.views[0]
  own.decision = own.side = 'corp'
  own.pickGroup = { commit: 'Trash' }
  const names = ['Cleaver', 'Daeg, First Net-Cat']
  own.actions = names.map((label, i) => ({ key: '7.' + i, kind: 'select', label }))
  const original = 'corp · Trash · ' + names.join(', ')
  file.decisions[1] = original
  const expected = joinMessages([msg('corp'), joinMessages([
    msg('Trash'), joinMessages(names.map(name => msg('@card', name)), ', '),
  ])])
  const migrated = (await importReplay(json(file))).tape
  assert.deepEqual(migrated.decisionMessages![1], expected)
  const downloaded = (await openReplay(structuredClone(file))).tape
  assert.deepEqual(downloaded.decisionMessages![1], expected)
  assert.equal(downloaded.decisions[1], original)
  const compact = JSON.parse(await replayJSON(migrated).text())
  assert.deepEqual((await importReplay(json(compact))).tape.decisionMessages![1], expected)

  // An omniscient recording is oriented to the viewer, but offers the
  // acting seat's menu even when the other player is watching.
  const omni = structuredClone(file)
  omni.perspective = 'omni'
  omni.views[0].side = 'runner'
  assert.deepEqual((await importReplay(json(omni))).tape.decisionMessages![1], expected)

  for (const change of [
    (t: Tape) => { t.views[0].actions.push({ ...own.actions[0], key: '7.2' }) },
    (t: Tape) => { t.views[0].actions.push({ key: '7.2', kind: 'select', label: 'Daeg' }) },
    (t: Tape) => { t.views[0].actions.pop() },
    (t: Tape) => { t.views[0].pickGroup = undefined },
    (t: Tape) => { t.views[0].pickGroup!.commit = 'Advance' },
    (t: Tape) => { t.decisions[1] = 'runner · Trash · ' + names.join(', ') },
    (t: Tape) => { t.decisions[1] = 'corp · Trash · Cleaver, Cleaver' },
    (t: Tape) => { t.decisions[1] = 'corp · Trash' },
    (t: Tape) => { t.decisions[1] = 'runner decision' },
    (t: Tape) => { t.perspective = 'omni'; t.views[0].decision = 'runner' },
    (t: Tape) => { t.perspective = 'omni'; t.decisions[1] = 'Trash · ' + names.join(', ') },
    (t: Tape) => { t.views[0].actions[0].labelMessage = msg('Unrelated {0}', msg('@legacy', 'literal')) },
  ]) {
    const ambiguous = structuredClone(file)
    change(ambiguous)
    if (ambiguous.views[0].actions[0]?.labelMessage)
      await assert.rejects(importReplay(json(ambiguous)), /Invalid position/)
    else {
      const noMenu = structuredClone(ambiguous)
      noMenu.views[0].actions = []
      const wouldRead = async (t: Tape) => (await importReplay(json(t))).tape.decisionMessages![1]
      assert.deepEqual(await wouldRead(ambiguous), await wouldRead(noMenu))
    }
  }
})

test('a retained event keeps its facts and a clipped play still identifies the original copy', async () => {
  const play = { kind: 'play', side: 'runner', eventId: 'first_play_copy', id: 'jailbreak', uid: 'copy1', at: 1 } as const
  const cause = { kind: 'card', id: play.id, uid: play.uid, playEvent: play.eventId } as const
  const draw = { kind: 'draw', side: 'runner', eventId: 'follow_up_draw', at: 2, count: 1, cause } as const
  const first = { ...position('runner'), logCount: 1, log: [], logMessages: [], eventCount: 1, events: [play] }
  const next = { ...first, logCount: 2, eventCount: 2, events: [draw] }
  type Board = Tape['views'][number]
  function formats(a: Board, b: Board) {
    const tape = recording('runner', [a, b])
    tape.decisionMessages = tape.decisions.map(text => msg(text))
    tape.moves = [{ kind: 'opening' }, { kind: 'credit', actor: 'runner' }]
    return [json(tape), json(compactTape(tape)), replayJSON(tape)]
  }
  for (const file of formats(first, next)) {
    const { tape } = await importReplay(file)
    assert.deepEqual(tape.views[1].events, [draw])
  }
  // A clip may start after the play and omit it altogether.
  const clipped = { ...first, events: [] }
  for (const file of formats(clipped, next))
    assert.deepEqual((await importReplay(file)).tape.views[1].events, [draw])

  async function reject(a: Board, b: Board) {
    for (const file of formats(a, b)) await assert.rejects(importReplay(file), /move 1/)
  }
  await reject(first, { ...next, events: [{ ...play, clickCost: 2 }, draw] })
  await reject(first, { ...next, events: [{ ...draw, cause: { ...cause, uid: 'copy2' } }] })
  await reject(first, { ...next, events: [{ ...draw, cause: { ...cause, playEvent: 'never_announced' } }] })
  await reject({ ...first, events: [{ ...draw, at: 1, cause: undefined, eventId: play.eventId }] }, next)
  await reject(first, { ...next, logCount: 0, events: [] })
  await reject(first, { ...next, events: [{ ...draw, at: 3, cause: undefined }] })
  const action = { kind: 'play', key: 'original_actor', uid: play.uid, id: play.id } as const
  await reject({ ...first, events: [{ ...play, action }] },
    { ...next, events: [{ ...draw, action: { ...action, uid: 'copy2' } }] })

  // A wider window can recover a clipped parent in the past. The same
  // play appearing as a new event would reverse the causal edge.
  const wider = { ...next, events: [play, draw] }
  for (const file of formats(next, wider))
    assert.deepEqual((await importReplay(file)).tape.views[1].events, [play, draw])
  await reject(next, { ...wider, eventCount: 3, events: [play] })
})
