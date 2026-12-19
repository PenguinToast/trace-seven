import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, board, exercise, install, live, pass, pick, run, scored, use, yes } from '../rulings/legacyBoardHelpers.ts'
import { registry } from '../../registry.ts'

for (const [id, origin] of [
  ['architect_deployment_test', 'deck'],
  ['new_construction', 'hand'],
  ['eminent_domain', 'hand'],
  ['eminent_domain', 'deck'],
] as const) {
  test(id + ' can install an agenda or rez a non-agenda from ' + origin, () => {
    for (const rez of [false, true]) {
      const g = board()
      g.active = 'corp'
      const expend = id === 'eminent_domain' && origin === 'hand'
      const p = expend ? add(g, id) : agenda(g, id)
      const prize = add(g, 'hostile_takeover', origin), asset = add(g, 'pad_campaign', origin)
      const [target, left] = rez ? [asset, prize] : [prize, asset]
      if (id === 'new_construction') p.counters.advancement = 5
      const flow = expend
        ? g.controlled('corp', registry[id].handAbilities!(g, p, 'corp', 'action')[0].exec!, p, 'expend')
        : id === 'new_construction' ? g.emit('advance', p) : g.score(p)
      exercise(flow, d => pick(d, target, 'Yes', 'New remote', 'Decline'))
      assert.equal(target.zone, 'installed')
      assert.equal(left.zone, origin)
      assert.equal(target.rezzed, rez)
      assert.equal(g.corp.credits, expend ? 29 : 30)
      assert.equal(p.zone, expend ? 'discard' : id === 'new_construction' ? 'installed' : 'scored')
    }
  })
}

test('Intake returns a virtual resource or a program while leaving connections and hardware installed', () => {
  for (const virtual of [true, false]) {
    const g = board(), p = add(g, 'intake', 'deck')
    const ordinary = install(g, 'kati_jones'), hardware = install(g, 'clone_chip')
    const program = install(g, 'corroder'), resource = install(g, 'ice_carver')
    const [target, left] = virtual ? [resource, program] : [program, resource]
    exercise(g.access(p), d => {
      if (d.options.some(o => o.card === target.uid)) {
        assert.ok(!d.options.some(o => o.card === ordinary.uid || o.card === hardware.uid))
        return pick(d, target)
      }
      return pass(d)
    })
    assert.equal(target.zone, 'hand')
    assert.equal(left.zone, 'installed')
  }
})

test('Perfect Recall prevents stealing or trashing matching copies only for this run', () => {
  for (const steal of [false, true]) {
    const g = board(), p = live(g, 'perfect_recall', 'rd')
    const prize = add(g, 'hostile_takeover'), asset = add(g, 'pad_campaign')
    const protectedCard = steal ? prize : asset
    const copy = add(g, protectedCard.id, 'deck')
    run(g)
    use(g, p, d => pick(d, protectedCard))
    exercise(g.access(copy), d => pick(d, /Trash/))
    assert.equal(copy.zone, 'deck')
    assert.equal(p.counters.power, 0)
    run(g)
    exercise(g.access(copy), d => pick(d, /Trash/))
    assert.ok((steal ? g.runner.scored : g.corp.discard).includes(copy))
  }
})

test('Off the Books reveals either an operation for HQ or a card the Corp can install', () => {
  for (const take of [true, false]) {
    const g = board(), p = scored(g, 'off_the_books', 1)
    g.active = 'corp'
    const operation = add(g, 'ipo', 'deck'), asset = add(g, 'pad_campaign', 'deck')
    const target = take ? operation : asset
    exercise(g.emit('turnEnd'), d => d.options.some(o => o.answer) ? yes(d) : pick(d, target, 'New remote'))
    assert.equal(target.zone, take ? 'hand' : 'installed')
    assert.equal(p.counters.agenda, 0)
    assert.ok(g.project('runner').log.some(l => l.includes(target.card.title)))
    assert.ok(!asset.rezzed)
  }
})

test('Reeducation returns the whole grip if its size exactly matches the cards put back from HQ', () => {
  const g = board(), p = agenda(g, 'reeducation')
  const a = add(g, 'ice_wall'), b = add(g, 'ipo')
  const x = add(g, 'diesel'), y = add(g, 'sure_gamble')
  const drawn = new Set(g.corp.deck.slice(0, 2))
  exercise(g.score(p), d => pick(d, b, a))
  assert.deepEqual(g.corp.deck.slice(-2), [b, a])
  assert.deepEqual(new Set(g.corp.hand), drawn)
  assert.deepEqual(new Set(g.runner.deck.slice(-2)), new Set([x, y]))
  assert.equal(g.runner.hand.length, 0)
})

test('Ares gives one bad publicity only if overadvancement actually trashes installed cards', () => {
  for (const [extra, count] of [[0, 2], [2, 0], [3, 2]]) {
    const g = board(), p = agenda(g, 'project_ares')
    const rig = ['corroder', 'clone_chip'].slice(0, count).map(id => install(g, id))
    p.counters.advancement = 4 + extra
    exercise(g.score(p))
    assert.equal(g.corp.badPub, extra && count ? 1 : 0)
    for (const t of rig) assert.equal(t.zone, extra ? 'discard' : 'installed')
  }
})

test('Nihongai looks below either threshold, Manta awards a click below six credits or on the last click', () => {
  for (const [credits, grip, clicks] of [[6, 2, 1], [5, 2, 1], [6, 1, 1], [6, 2, 0]]) {
    const g = board(), swap = live(g, 'nihongai_grid', 'rd')
    const top = g.corp.deck[0], replacement = add(g, 'palisade')
    for (let i = 0; i < grip; ++i) add(g, 'diesel')
    g.runner.credits = credits
    g.runner.clicks = clicks
    run(g).successful = true
    exercise(g.emit('success'), d => pick(d, 'Yes', top, replacement))
    assert.equal(g.corp.deck[0], credits < 6 || grip < 2 ? replacement : top)
    exercise(g.trash(swap))
    live(g, 'manta_grid', 'rd')
    exercise(g.emit('runEnd'))
    assert.equal(g.flags.nextClicks || 0, credits < 6 || !clicks ? 1 : 0)
  }
})

test('New Construction requires a new remote and reveals an agenda only at five counters', () => {
  for (const n of [4, 5]) {
    const g = board(), p = agenda(g, 'new_construction')
    const central = add(g, 'bamboo_dome'), prize = add(g, 'hostile_takeover')
    p.counters.advancement = n
    exercise(g.emit('advance', p), d => {
      assert.ok(!d.options.some(o => o.card === central.uid))
      return pick(d, prize)
    })
    assert.equal(prize.zone, 'installed')
    assert.notEqual(prize.server, p.server)
    assert.equal(prize.rezzed, false)
    assert.equal(!!g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(prize.id)), n === 5)
  }
})
