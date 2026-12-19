import { eventNumber } from '../../engine/eventWindow.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, add, identity, install, activate, step, start, exercise, pass, run } from '../rulings/corpRulingsHelpers.ts'

function runnerTurn(g: ReturnType<typeof fixture>) {
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('corp').decision === 'corp') step(g, 'select')
}

test('Arissana shows the sole paid install before charging. Madani already quoted the exact copy and cost', () => {
  for (const hosted of [false, true]) {
    const g = fixture(true)
    runnerTurn(g)
    g.runner.hand.length = 0
    const card = add(g, 'cleaver')
    const source = hosted ? install(g, 'madani') : identity(g, 'arissana_rocha_nahu_street_artist')
    if (hosted) g.host(source, card)
    activate(g, install(g, 'palisade', 'rd'))
    const view = () => g.project('runner')
    g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    const activateTool = view().actions.find(a => a.card === source.uid)!
    if (hosted) assert.match(activateTool.label, /Cleaver · 3₡/)
    const before = g.runner.credits
    g.apply('runner', activateTool.key)
    if (!hosted) {
      assert.equal(g.runner.credits, before)
      assert.equal(card.zone, 'hand')
      assert.equal(view().actions[0].installCost, 3)
      assert.ok(!g.project('corp').actions.length)
      step(g, 'select', card)
    }
    assert.equal(card.zone, 'installed')
    assert.equal(g.runner.credits, before - 3)
  }
})

test('Different secret Corp bids produce identical Runner and public views until the reveal', () => {
  const bid = (amount: number) => {
    const g = fixture(true)
    runnerTurn(g)
    const adrian = install(g, 'adrian_seis', 'hq')
    activate(g, adrian)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    step(g, 'continue')
    const spend = (side: 'corp' | 'runner', n: number) =>
      g.apply(side, g.project(side).actions.find(a => a.pickPurpose === 'psiBid' && a.mode === n)!.key)
    spend('corp', amount)
    assert.equal(g.frame().reversible, true)
    const sealed = [g.project('runner'), g.project('spectator')]
    assert.equal(sealed[0].psiBid?.id, adrian.id)
    assert.equal(sealed[0].promptMessage?.key, 'Psi game · Matching bids · {0} · Different bids · {1}')
    assert.deepEqual(sealed[0].promptMessage?.args?.[0], sealed[0].psiBid?.matchMessage)
    assert.deepEqual(sealed[0].promptMessage?.args?.[1], sealed[0].psiBid?.differMessage)
    assert.equal(sealed[1].promptMessage, undefined)
    spend('runner', 0)
    assert.equal(g.frame().reversible, false)
    for (const side of ['runner', 'corp', 'spectator'] as const) {
      const result = g.project(side).events!.findLast(e => e.kind === 'psi')!
      assert.equal(result.corp, amount)
      assert.equal(result.runner, 0)
      assert.equal(result.effect, amount ? sealed[0].psiBid!.differ : sealed[0].psiBid!.match)
      assert.deepEqual(result.effectMessage, amount ? sealed[0].psiBid!.differMessage : sealed[0].psiBid!.matchMessage)
    }
    return sealed
  }
  const zero = bid(0), two = bid(2)
  assert.deepEqual(zero, two)
})

test('A mulligan records a fresh hand without disclosing either set of handles to the opponent', () => {
  const g = fixture()
  const first = g.corp.hand.map(p => p.uid)
  step(g, 'mulligan')
  const next = g.corp.hand.map(p => p.uid)
  assert.equal(new Set([...first, ...next]).size, 10)
  for (const seat of ['corp', 'runner'] as const) {
    const draws = g.project(seat).events!.filter(e => e.kind === 'draw').filter(e => e.side === 'corp')
    assert.deepEqual(draws.map(e => e.count), [5, 5])
    assert.deepEqual(draws.map(e => e.uids), seat === 'corp' ? [first, next] : [undefined, undefined])
  }
})

test('Simultaneous draws only identify visible hands after The Class Act changes the top of the stack', () => {
  const g = fixture(true)
  start(g)
  install(g, 'the_class_act')
  const picked = add(g, 'cleaver', 'deck')
  const bottom = add(g, 'sure_gamble', 'deck')
  const corp = g.corp.deck[0]
  exercise(g.drawTogether(), d => d.options.findIndex(o => o.card === bottom.uid))
  assert.equal(g.runner.deck.at(-1), bottom)
  const handUid = picked.uid
  g.move(picked, 'deck')
  assert.notEqual(picked.uid, handUid)
  for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const v = g.project(seat)
    const draws = v.events!.filter(e => e.kind === 'draw').slice(-2)
    assert.deepEqual(draws.map(({ at, cause, ...event }) => event), [
      { kind: 'draw', side: 'corp', count: 1, ...(seat === 'corp' || seat === 'omni' ? { uids: [corp.uid] } : {}) },
      { kind: 'draw', side: 'runner', count: 1, ...(seat === 'runner' || seat === 'omni' ? { uids: [handUid] } : {}) },
    ])
  }
})

test('Trashing facedown cards preserves an installed slot but keeps the HQ handle and both titles private', () => {
  const g = fixture(true)
  const installed = install(g, 'spin_doctor', 'new')
  const held = add(g, 'hedge_fund')
  const slot = installed.uid, hand = held.uid, server = installed.server
  exercise(g.trashMany([installed, held], 'corp'))
  assert.notEqual(installed.uid, slot)
  assert.notEqual(held.uid, hand)
  for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const full = seat === 'corp' || seat === 'omni'
    const events = g.project(seat).events!.filter(e => e.kind === 'trash')
    assert.deepEqual(events.map(e => [e.side, e.zone, e.from, e.uid, e.id]), [
      ['corp', 'installed', server, slot, full ? installed.id : undefined],
      ['corp', 'hand', 'hq', full ? hand : undefined, full ? held.id : undefined],
    ])
  }
})

test('Paying to trash a card accessed in R&D makes the title public without exposing the deck handle', () => {
  const g = fixture()
  const card = add(g, 'spin_doctor', 'deck')
  const oldUid = card.uid
  exercise(g.access(card), d => d.options.findIndex(o => o.access === 'trash'))
  for (const seat of ['corp', 'runner'] as const) {
    const events = g.project(seat).events!
    const trash = events.filter(e => e.kind === 'trash').at(-1)!
    assert.equal(trash.id, card.id)
    assert.equal(trash.zone, 'deck')
    assert.equal(trash.from, 'rd')
    assert.ok(!JSON.stringify(events).includes(oldUid))
  }
})

test('Trashed Nanuq leaves the game while damage losses produce only the damage receipt', () => {
  const g = fixture()
  const card = install(g, 'nanuq')
  exercise(g.trash(card))
  exercise(g.damage(2))
  for (const seat of ['corp', 'runner'] as const) {
    const events = g.project(seat).events!
    const trashed = events.filter(e => e.kind === 'trash')
    assert.equal(trashed.length, 1)
    assert.equal(trashed[0].id, card.id)
    assert.equal(trashed[0].removed, true)
    assert.equal(events.filter(e => e.kind === 'damage').at(-1)!.lost.length, 2)
  }
})

test('The Price quotes the discounted cost and console conflict only on an eligible copy', () => {
  const g = fixture()
  const installed = install(g, 'masterwork_v37')
  const old = add(g, 'carnivore', 'discard')
  const price = add(g, 'the_price')
  const replacement = add(g, 'carnivore', 'deck')
  const free = add(g, 'cleaver', 'deck')
  add(g, 'sure_gamble', 'deck')
  add(g, 'overclock', 'deck')
  runnerTurn(g)
  step(g, 'play', price)
  const v = g.project('runner')
  const a = v.actions.find((o) => o.card === replacement.uid)!
  assert.equal(v.focus?.uid, price.uid)
  assert.ok(!v.actions.some((o) => o.card === old.uid))
  assert.equal(a.installCost, 1)
  assert.equal(v.actions.find((o) => o.card === free.uid)?.installCost, 0)
  assert.deepEqual(a.replaces, [installed.card.title])
  assert.deepEqual(g.project('corp').actions, [])
  g.apply('runner', a.key)
  assert.equal(g.runner.credits, v.runner.credits - a.installCost)
  assert.equal(replacement.zone, 'installed')
  assert.equal(installed.zone, 'discard')
})

test('Rigging Up pauses before a mandatory sole install would trash the existing console', () => {
  const g = fixture()
  const original = install(g, 'masterwork_v37')
  g.runner.hand.length = 0
  const next = add(g, 'carnivore')
  const event = add(g, 'rigging_up')
  runnerTurn(g)
  step(g, 'play', event)
  const v = g.project('runner')
  assert.equal(v.actions.length, 1)
  assert.deepEqual(v.actions[0].replaces, [original.card.title])
  assert.equal(original.zone, 'installed')
  step(g, 'select', next)
  assert.equal(next.zone, 'installed')
  assert.equal(original.zone, 'discard')
})

test('Retirement Plan shows the two-click cost and warns before replacing a remote agenda', () => {
  const g = fixture()
  const existing = install(g, 'offworld_office', 'new')
  const candidate = add(g, 'nico_campaign', 'discard')
  const op = add(g, 'retirement_plan')
  start(g)
  const v = g.project('corp')
  assert.equal(v.actions.find((a) => a.card === op.uid)?.clickCost, 2)
  step(g, 'play', op)
  const sites = g.project('corp')
  const replace = sites.actions.find((a) => a.server === existing.server)!
  assert.equal(replace.installCost, 0)
  assert.deepEqual(replace.replaces, [existing.card.title])
  assert.equal(sites.actions.find((a) => a.server === 'new')?.replaces, undefined)
  assert.deepEqual(g.project('runner').actions, [])
  g.apply('corp', replace.key)
  assert.equal(g.corp.clicks, v.corp.clicks - 2)
  assert.equal(candidate.zone, 'installed')
  assert.equal(existing.zone, 'discard')
})

test('Harmony AR Therapy reports distinct choices, excludes both copies and keeps progress private', () => {
  const g = fixture()
  const picked = add(g, 'cleaver', 'discard')
  const other = add(g, 'cleaver', 'discard')
  add(g, 'unity', 'discard')
  const event = add(g, 'harmony_ar_therapy')
  runnerTurn(g)
  step(g, 'play', event)
  assert.deepEqual(g.project('runner').pickProgress, { picked: [], limit: 2 })
  step(g, 'select', picked)
  const next = g.project('runner')
  assert.deepEqual(next.pickProgress, { picked: [picked.uid], limit: 2 })
  assert.equal(g.project('corp').pickProgress, undefined)
  assert.ok(!next.actions.some((a) => a.id === 'cleaver'))
  step(g, 'choice')
  assert.equal(g.project('runner').pickProgress, undefined)
  assert.equal(picked.zone, 'deck')
  assert.equal(other.zone, 'discard')
})

test('Access order links exposed and facedown root slots without identifying central contents', () => {
  for (const server of ['hq', 'rd']) {
    const g = fixture()
    const hidden = install(g, 'manegarm_skunkworks', server)
    const known = install(g, 'anoetic_void', server)
    activate(g, known)
    let checked = false
    exercise(g.makeRun(server), (d) => {
      if (d.options[0].pickPurpose === 'access' && !checked) {
        checked = true
        const concealed = d.options.find((o) => o.card === hidden.uid)!
        assert.equal(concealed.cardPick, true)
        assert.equal(concealed.id, undefined)
        assert.ok(!concealed.label.includes(hidden.card.title))
        assert.equal(d.options.find((o) => o.card === known.uid)?.id, known.id)
        const central = d.options.at(-1)!
        assert.equal(central.id, undefined)
        assert.equal(central.card, undefined)
        assert.equal(central.cardPick, undefined)
        return d.options.indexOf(concealed)
      }
      return pass(d)
    })
    assert.ok(checked)
  }
})

test('An unaffordable steal explains its cost only to the Runner and leaves R&D untouched', () => {
  const g = fixture(true)
  runnerTurn(g)
  const top = add(g, 'bellona', 'deck')
  g.runner.credits = 4
  const action = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!
  g.apply('runner', action.key)
  step(g, 'continue')
  const v = g.project('runner')
  assert.equal(v.phase, 'access')
  assert.match(v.pickHint!, /5₡.*4₡/)
  assert.deepEqual(v.actions.map(a => a.access), ['leave'])
  for (const viewer of ['corp', 'spectator'] as const) {
    const other = g.project(viewer)
    assert.equal(other.pickHint, undefined)
    assert.equal(other.focus, undefined)
    assert.equal(other.accessing, undefined)
    assert.deepEqual(other.actions, [])
    assert.ok(!other.events?.some(e => e.kind === 'run' && e.access))
  }
  g.apply('runner', v.actions[0].key)
  assert.equal(g.corp.deck[0], top)
  assert.equal(g.runner.credits, 4)
  assert.equal(g.runner.points, 0)
})

test('A repeated R&D access keeps the declined steal private and quotes the second payment independently', () => {
  const g = fixture(true)
  runnerTurn(g)
  const steal = add(g, 'bellona', 'deck')
  const decline = add(g, 'bellona', 'deck')
  g.flags.nextMainAccess = 1
  g.runner.credits = 6
  const action = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!
  g.apply('runner', action.key)
  step(g, 'continue')
  const first = g.project('runner')
  assert.equal(first.priorAccess, undefined)
  g.apply('runner', first.actions.find(a => a.access === 'leave')!.key)
  const next = g.project('runner')
  assert.deepEqual(next.priorAccess, { id: decline.id, index: 1, summary: 'Left in R&D', summaryMessage: { key: 'Left in R&D' } })
  assert.equal(g.project('corp').priorAccess, undefined)
  assert.equal(g.project('spectator').priorAccess, undefined)
  const pay = next.actions.find(a => a.access === 'steal')!
  assert.equal(pay.poolAfter, 1)
  g.apply('runner', pay.key)
  assert.equal(g.runner.credits, pay.poolAfter)
  assert(g.runner.scored.includes(steal))
  assert.equal(g.corp.deck[0], decline)
  assert.equal(g.project('runner').priorAccess, undefined)
})

test('A trash cost payable with hosted credits does not predict a pool debit', () => {
  const g = fixture()
  const azimat = install(g, 'azimat')
  const asset = add(g, 'nico_campaign', 'deck')
  const balance = g.runner.credits
  exercise(g.access(asset), d => {
    const trash = d.options.find(o => o.access === 'trash')!
    assert.equal(trash.creditCost, 2)
    assert.equal(trash.poolAfter, undefined)
    return d.options.indexOf(trash)
  })
  assert.equal(azimat.counters.credit, 0)
  assert.equal(g.runner.credits, balance)
  assert.equal(asset.zone, 'discard')
})

test('Archives reports a missed steal only to the Runner and still batches the remaining cards', () => {
  const g = fixture(true)
  const r = run(g)
  r.server = 'archives'
  g.runner.credits = 4
  for (let i = 0; i < 7; i++) add(g, 'hedge_fund', 'discard')
  const agenda = add(g, 'bellona', 'discard')
  exercise(g.breach('archives'), d => assert.fail(d.prompt))
  assert.equal(r.accessed, 8)
  assert.equal(agenda.zone, 'discard')
  for (const seat of ['runner', 'corp', 'spectator'] as const) {
    const view = g.project(seat)
    assert.equal(view.events!.some(e => e.kind === 'run' && e.blockedSteal === agenda.id), seat === 'runner')
    assert.equal(view.log.some(line => /Bellona.*5₡.*4₡/.test(line)), seat === 'runner')
  }
})

test('Each private R&D access has a distinct ordinal, even for consecutive copies and a repeat breach', () => {
  const g = fixture()
  const r = run(g)
  r.extra = 1
  add(g, 'spin_doctor', 'deck')
  const first = add(g, 'spin_doctor', 'deck')
  const before = g.project('corp')
  for (let i = 0; i < 2; i++) exercise(g.breach('rd'))
  assert.equal(g.corp.deck[0], first)
  const seen = g.project('runner').events!.flatMap(e =>
    e.kind === 'run' && e.access ? [{ at: e.at, ...e.access }] : [])
  assert.equal(new Set(seen.map(e => e.at)).size, 4)
  assert.deepEqual(seen.map(e => e.index), [1, 2, 1, 2])
  assert.ok(seen.every(e => e.from === 'rd' && e.total === 2 && e.id === first.id))
  assert.equal(g.project('corp').logCount, before.logCount)
  assert.deepEqual(g.project('corp').events, before.events)
})

test('A breach of another central starts at one and caps its access count at the available cards', () => {
  const g = fixture()
  g.corp.hand.length = 0
  const card = add(g, 'hedge_fund')
  const r = run(g)
  r.extra = 2
  r.accessed = 2
  exercise(g.breach('hq'))
  assert.equal(r.server, 'rd')
  assert.equal(r.accessed, 3)
  for (const seat of ['runner', 'corp'] as const) {
    const seen = g.project(seat).events!.flatMap(e => e.kind === 'run' && e.access ? [e.access] : [])
    assert.deepEqual(seen, [{ id: card.id, from: 'hq', index: 1, total: 1 }])
  }
})

test('Complete Image lets the Corp name cards outside the opposing deck without exposing any copy IDs', () => {
  const g = fixture()
  g.runner.points = 3
  g.flags.lastSuccess = 1
  let checked = false
  exercise(g.play(add(g, 'complete_image')), (d) => {
    if (d.prompt !== 'Name a card') return pass(d)
    checked = true
    const held = g.runner.hand[0].id
    const deck = new Set([...g.runner.deck, ...g.runner.hand].map((p) => p.id))
    assert.ok(d.options.every((a) => a.kind === 'choice' && a.cardPick && a.id && !a.card))
    assert.ok(d.options.some((a) => a.id === held))
    const unavailable = d.options.findIndex((a) => !deck.has(a.id!))
    assert.ok(unavailable >= 0)
    return unavailable
  })
  assert.ok(checked)
})

test('Stargate offers each revealed position in order without tracking other R&D cards by UID', () => {
  const g = fixture(true)
  const gate = install(g, 'stargate')
  const third = add(g, 'hedge_fund', 'deck')
  const second = add(g, 'offworld_office', 'deck')
  const first = add(g, 'hedge_fund', 'deck')
  exercise(g.makeRun('rd', gate), (d) => {
    if (d.prompt !== 'Trash one of these cards') return pass(d)
    assert.deepEqual(d.options.map((a) => a.id), [first.id, second.id, third.id])
    assert.ok(d.options.every((a) => a.cardPick && !a.card))
    for (const seat of ['runner', 'corp', 'spectator', 'omni'] as const) {
      const reveal = g.project(seat).events!.find(e => e.kind === 'reveal')!
      assert.ok(reveal.action?.key)
      assert.deepEqual(reveal, {
        kind: 'reveal', side: 'runner', ids: [first.id, second.id, third.id],
        from: 'deck', source: gate.id, at: reveal.at, cause: { kind: 'card', id: gate.id, uid: gate.uid },
        action: { kind: 'ability', key: reveal.action.key, id: gate.id, uid: gate.uid },
      })
    }
    return 2
  })
  assert.equal(first.zone, 'deck')
  assert.equal(third.zone, 'discard')
})

test('Chrysopoeian Skimming’s private look does not broadcast a public reveal', () => {
  const g = fixture(true)
  g.active = 'runner'
  add(g, 'bellona')
  const top = add(g, 'offworld_office', 'deck')
  exercise(g.operation(add(g, 'chrysopoeian_skimming'), 0), pass)
  const runner = g.project('runner')
  assert.ok(runner.log.some(line => line.startsWith('Top of R&D · ' + top.card.title)))
  const peek = runner.events!.find(e => e.kind === 'look')!
  const action = runner.events!.find(e => e.kind === 'play' && e.id === 'chrysopoeian_skimming')!.action
  assert.ok(action)
  assert.deepEqual(peek, { kind: 'look', side: 'runner', deck: 'corp', revealed: true,
    ids: g.corp.deck.slice(0, 3).map(p => p.id), at: peek.at, action,
    cause: { kind: 'card', id: action.id, uid: action.uid, playEvent: eventNumber(runner, runner.events!.find(e => e.kind === 'play')!) } })
  assert.ok(!JSON.stringify(g.moveOutcomes).includes(top.id))
  for (const seat of ['corp', 'spectator'] as const)
    assert.ok(!g.project(seat).events?.some(e => e.kind === 'look' || e.kind === 'reveal'))
})

test('A public reveal cannot identify a different copy or a private selection from a group', () => {
  for (const group of [false, true]) {
    const g = fixture(true)
    const a = add(g, 'cleaver', 'deck'), b = add(g, 'cleaver', 'deck')
    g.revealCards('runner', group ? [a, b] : [a])
    g.move(b, 'hand')
    for (const seat of ['corp', 'spectator'] as const) {
      const move = g.project(seat).events!.find(e => e.kind === 'transfer')!
      assert.equal(move.revealed, undefined)
      assert.equal(move.handUid, undefined)
    }
  }
})
