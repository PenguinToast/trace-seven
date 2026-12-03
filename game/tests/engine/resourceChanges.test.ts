import test from 'node:test'
import assert from 'node:assert/strict'
import {
  add, exercise, fixture, identity, idx, install, live, pass, run, standIn, start, step,
} from '../rulings/corpRulingsHelpers.ts'

test('Run taxes belong to the charging copy even when a different card started the run', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'cold_site_server', 'rd').counters.power = 2
  const toll = live(g, 'cold_site_server', 'hq')
  toll.counters.power = 2
  const run = install(g, 'beatriz_friere_gonzalez')
  start(g)
  step(g, 'ability', run)
  const source = ({ uid, id }: typeof run) => ({ uid, id })
  const first = g.project('spectator')
  assert.deepEqual(first.clickChanges, [{ side: 'runner', before: 4, amount: -2, source: source(run) }])
  g.apply('runner', g.project('runner').actions.find(a => a.answer)!.key)
  for (const seat of ['runner', 'corp', 'spectator', 'omni'] as const) {
    const view = g.project(seat)
    assert.equal(view.runner.clicks, 0)
    assert.equal(view.runSource?.uid, run.uid)
    assert.deepEqual(view.clickChanges, [{ side: 'runner', before: 2, amount: -2, source: source(toll) }])
  }
  assert.equal(first.clickChanges![0].source?.uid, run.uid)
})

test('Hidden cards cannot disclose a handle through a multi-click cost', () => {
  const g = fixture(true)
  const hidden = add(g, 'kakurenbo')
  g.changeClicks('corp', -3, hidden)
  assert.equal(g.project('runner').clickChanges, undefined)
  g.move(hidden, 'deck')
  g.move(hidden, 'other')
  assert.equal(g.project('spectator').clickChanges, undefined)
})

test('Hedge Fund reports both the cost and payout to both seats, once', () => {
  const g = fixture()
  const hedge = add(g, 'hedge_fund')
  start(g)
  step(g, 'play', hedge)
  const payout = g.project('runner')
  assert.deepEqual(payout.resources, [
    { side: 'corp', kind: 'credits', reason: 'paid', amount: -5, source: 'Hedge Fund', sourceId: hedge.id },
    { side: 'corp', kind: 'credits', amount: 9, source: 'Hedge Fund', sourceId: hedge.id },
  ])
  assert.deepEqual(g.project('corp').resources, payout.resources)
  assert.deepEqual(payout.log.filter(line => line.includes('gains 9 credits')), ['corp gains 9 credits · Hedge Fund'])
  step(g, 'credit')
  assert.deepEqual(g.project('runner').resources, [
    { side: 'corp', kind: 'credits', amount: 1, source: 'Gain credit' },
  ])
  assert.equal(payout.resources.length, 2)
})

test('Paying Funhouse from three accounts identifies the ice, the bank and GameNET separately', () => {
  const g = fixture()
  const id = identity(g, 'gamenet_where_dreams_are_real')
  const ice = live(g, 'funhouse', 'rd')
  const bank = install(g, 'cezve')
  g.active = 'runner'
  g.corp.badPub = 1
  start(g)
  const choose = (label: string) =>
    g.apply('runner', g.project('runner').actions.find(a => a.label === label)!.key)
  choose('Run R&D')
  assert.deepEqual(g.project('runner').resources, [
    { side: 'runner', kind: 'runCredits', amount: 1, source: 'Bad publicity' },
  ])
  choose('Take 1 tag')
  assert.deepEqual(g.project('runner').resources, [
    { side: 'runner', kind: 'tags', amount: 1, source: 'Funhouse', sourceId: 'funhouse', sourceUid: ice.uid },
  ])
  step(g, 'continue')
  choose('Pay 4 credits')
  const changes = g.project('corp').resources!
  assert.deepEqual(changes.filter(e => e.side === 'runner'), [
    { side: 'runner', kind: 'runCredits', reason: 'paid', amount: -1, source: 'Funhouse', sourceId: 'funhouse' },
    { side: 'runner', kind: 'storedCredits', reason: 'paid', amount: -2, source: 'Funhouse', sourceId: 'funhouse', bank: bank.card.title, bankUid: bank.uid },
    { side: 'runner', kind: 'credits', reason: 'paid', amount: -1, source: 'Funhouse', sourceId: 'funhouse' },
  ])
  assert.deepEqual(changes.filter(e => e.side === 'corp'), [
    { side: 'corp', kind: 'credits', amount: 1, source: id.card.title, sourceId: id.id, identity: id.id },
  ])
  assert.ok(g.project('runner').log.includes('corp gains 1 credit · ' + id.card.title))
  assert.equal(g.runner.tags, 1)
})

test('Whitespace only reports credits actually lost, separately from unused run credits expiring', () => {
  const g = fixture()
  live(g, 'whitespace', 'rd')
  g.corp.badPub = 2
  g.runner.credits = 1
  exercise(g.makeRun('rd'), pass)
  assert.deepEqual(g.project('runner').resources, [
    { side: 'runner', kind: 'runCredits', amount: 2, source: 'Bad publicity' },
    { side: 'runner', kind: 'credits', amount: -1, source: 'Whitespace', sourceId: 'whitespace' },
    { side: 'runner', kind: 'runCredits', amount: -2, source: 'Run ends', reason: 'expired' },
  ])
  assert.ok(g.project('runner').log.includes('runner loses 1 credit · Whitespace'))
})

test('The cost to run HQ names both cards imposing it and excludes taxes on other servers', () => {
  const g = fixture()
  const id = identity(g, 'earth_station_sea_headquarters')
  const tax = live(g, 'reduced_service', 'hq')
  tax.counters.power = 1
  live(g, 'cold_site_server', 'rd').counters.power = 1
  g.active = 'runner'
  start(g)
  const hq = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', hq.key)
  assert.deepEqual(g.project('runner').resources, [
    { side: 'runner', kind: 'credits', reason: 'paid', amount: -3, source: id.card.title + ' + ' + tax.card.title },
  ])
})

test('Removing a tag separates the basic action from Valentina’s triggered refund', () => {
  const g = fixture()
  const valentina = install(g, 'valentina_ferreira_carvalho')
  g.runner.tags = 1
  g.active = 'runner'
  start(g)
  step(g, 'remove-tag')
  assert.deepEqual(g.project('corp').resources, [
    { side: 'runner', kind: 'credits', reason: 'paid', amount: -2, source: 'Remove tag' },
    { side: 'runner', kind: 'tags', amount: -1, source: 'Remove tag' },
    { side: 'runner', kind: 'credits', amount: 1, source: valentina.card.title, sourceId: valentina.id, sourceUid: valentina.uid },
  ])
  assert.ok(g.project('runner').log.includes('runner gains 1 credit · ' + valentina.card.title))
})

test('A tag prevention payment keeps its source and only surviving tags count', t => {
  const g = fixture()
  const op = add(g, 'oppo_research')
  const id = g.runner.identity
  standIn(t, id, {
    on: { beforeTag: function* (game) {
      yield* game.fund('runner', 1)
      game.flags.incomingTags--
    } },
  })
  exercise(g.operation(op, 0), pass)
  exercise(g.tag(1), pass)
  assert.deepEqual(g.project('runner').resources, [
    { side: 'runner', kind: 'credits', reason: 'paid', amount: -1, source: id.card.title, sourceId: id.id, identity: id.id },
    { side: 'runner', kind: 'tags', amount: 1, source: op.card.title, sourceId: op.id },
    { side: 'runner', kind: 'credits', reason: 'paid', amount: -1, source: id.card.title, sourceId: id.id, identity: id.id },
  ])
})

test('The last Telework Contract withdrawal survives the card leaving the rig', () => {
  const g = fixture()
  const p = install(g, 'telework_contract')
  const sourceUid = p.uid
  p.counters.credit = 3
  g.active = 'runner'
  start(g)
  step(g, 'ability', p)
  assert.equal(p.zone, 'discard')
  assert.deepEqual(g.project('corp').resources, [
    { side: 'runner', kind: 'storedCredits', amount: -3, source: p.card.title, sourceId: p.id, bank: p.card.title, sourceUid },
    { side: 'runner', kind: 'credits', amount: 3, source: p.card.title, sourceId: p.id, sourceUid },
  ])
})

test('A private source cannot gain a public payout link by becoming visible during its effect', () => {
  const g = fixture(true)
  const hidden = install(g, 'regolith_mining_license', 'new')
  const before = g.project('spectator')
  exercise(g.controlled('corp', function* () {
    g.gain('corp', 2)
    hidden.faceup = true
    g.gain('corp', 1, hidden)
  }, hidden))
  for (const seat of ['spectator', 'runner'] as const) {
    const v = g.project(seat)
    assert.equal(v.corp.credits, before.corp.credits + 3)
    assert.deepEqual(v.resources?.map(r => [r.amount, r.source, r.sourceId, r.sourceUid]), [
      [2, 'Card ability', undefined, undefined], [1, 'Card ability', undefined, undefined],
    ])
    assert.ok(!v.log.some(line => line.includes(hidden.card.title)))
  }
})

test('The install fee for a second ice does not identify it, even when it came from faceup Archives', () => {
  const g = fixture(true)
  install(g, 'whitespace', 'rd')
  const ice = add(g, 'ping', 'discard')
  ice.faceup = true
  exercise(g.install(ice, 'rd'), pass)
  assert.equal(ice.faceup, false)
  for (const seat of ['runner', 'spectator'] as const) {
    assert.deepEqual(g.project(seat).resources, [
      { side: 'corp', kind: 'credits', reason: 'paid', amount: -1, source: 'Install' },
    ])
  }
  assert.deepEqual(g.project('corp').resources, [
    { side: 'corp', kind: 'credits', reason: 'paid', amount: -1, source: ice.card.title, sourceId: ice.id },
  ])
})

test('A Synapse interrupt before rez hides the ice paying the tag and credit costs from the Runner', () => {
  const g = fixture()
  const id = identity(g, 'synapse_global_faster_than_thought')
  const ice = install(g, 'piranhas', 'rd')
  add(g, 'offworld_office')
  g.runner.tags = 1
  let interrupted = false
  exercise(g.rez(ice), d => {
    if (d.focus === ice) return idx(d, 'Remove 1 tag')
    assert.equal(d.focus, id)
    assert.equal(ice.rezzed, false)
    const own = g.project('corp').resources!
    assert.deepEqual(own, [
      { side: 'corp', kind: 'credits', reason: 'paid', amount: -5, source: ice.card.title, sourceId: ice.id },
      { side: 'runner', kind: 'tags', amount: -1, source: ice.card.title, sourceId: ice.id },
    ])
    assert.deepEqual(g.project('runner').resources, own.map(({ sourceId, ...e }) => ({ ...e, source: 'Rez' })))
    interrupted = true
    return pass(d)
  })
  assert.ok(interrupted && ice.rezzed)
})

test('Paying a steal cost before a Shackleton interrupt keeps the R&D access private from the Corp', () => {
  const g = fixture()
  const grid = live(g, 'shackleton_grid', 'rd')
  const agenda = add(g, 'bellona', 'deck')
  g.active = 'runner'
  run(g).credits = 1
  let interrupted = false
  exercise(g.access(agenda), d => {
    if (d.side === 'runner') return idx(d, /^Steal/)
    assert.equal(d.focus, grid)
    assert.equal(agenda.zone, 'deck')
    const own = g.project('runner').resources!
    assert.deepEqual(own, [
      { side: 'runner', kind: 'runCredits', reason: 'paid', amount: -1, source: agenda.card.title, sourceId: agenda.id },
      { side: 'runner', kind: 'credits', reason: 'paid', amount: -4, source: agenda.card.title, sourceId: agenda.id },
    ])
    assert.deepEqual(g.project('corp').resources, own.map(({ sourceId, ...e }) => ({ ...e, source: 'Access' })))
    interrupted = true
    return pass(d)
  })
  assert.ok(interrupted)
  assert.equal(agenda.zone, 'scored')
})

test('An advance records the account the Corp actually chose, without naming the target', t => {
  const g = fixture()
  const target = install(g, 'offworld_office', 'new')
  const bank = live(g, 'regolith_mining_license')
  standIn(t, bank, { creditFor: (_g, _p, purpose) => purpose === 'advance' })
  start(g)
  g.manualFunding.corp = true
  const credits = bank.counters.credit
  const advance = (n: number) => {
    step(g, 'advance', target)
    assert.equal(g.project('runner').advancements, undefined)
    const pay = g.project('corp').actions.find(a => a.mode === n)!
    g.apply('corp', pay.key)
    return g.project('runner').advancements
  }
  assert.deepEqual(advance(0), [{ uid: target.uid, amount: 1, source: 'pool' }])
  assert.deepEqual(advance(1), [{ uid: target.uid, amount: 1, source: { uid: bank.uid, id: bank.id } }])
  assert.equal(target.counters.advancement, 2)
  assert.equal(bank.counters.credit, credits - 1)
})

test('Seamless Launch reports the played copy and both counters only after target selection', () => {
  const g = fixture()
  const target = install(g, 'urtica_cipher', 'new')
  install(g, 'offworld_office', 'new')
  add(g, 'seamless_launch', 'discard')
  const op = add(g, 'seamless_launch')
  start(g)
  step(g, 'play', op)
  assert.equal(g.project('runner').advancements, undefined)
  step(g, 'select', target)
  assert.equal(op.zone, 'discard')
  assert.equal(target.counters.advancement, 2)
  const expected = [{ uid: target.uid, amount: 2, source: { uid: op.uid, id: op.id } }]
  assert.deepEqual(g.project('corp').advancements, expected)
  assert.deepEqual(g.project('runner').advancements, expected)
  step(g, 'credit')
  assert.equal(g.project('runner').advancements, undefined)
})

test('Hearts and Minds distinguishes a hidden donor from its own bonus placement', () => {
  const g = fixture()
  const hearts = live(g, 'hearts_and_minds')
  const donor = install(g, 'offworld_office', 'new')
  const target = install(g, 'urtica_cipher', 'new')
  donor.counters.advancement = 1
  exercise(g.emit('turnStart'), d => idx(d, target) >= 0 ? idx(d, target) : idx(d, donor))
  assert.equal(target.counters.advancement, 2)
  assert.equal(donor.counters.advancement, 0)
  const bonus = { uid: target.uid, amount: 1, source: { uid: hearts.uid, id: hearts.id } }
  assert.deepEqual(g.project('runner').advancements, [
    { uid: target.uid, amount: 1, source: { uid: donor.uid } }, bonus,
  ])
  assert.deepEqual(g.project('corp').advancements, [
    { uid: target.uid, amount: 1, source: { uid: donor.uid, id: donor.id } }, bonus,
  ])
})
