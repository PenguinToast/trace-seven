import assert from 'node:assert/strict'
import test from 'node:test'
import { reopen } from './restore.ts'
import { cardAbilities, responseWindow } from '../../engine/actions.ts'
import { positionAt } from '../../engine/effects.ts'
import { priorityStop } from '../../engine/priority.ts'
import { registry } from '../../registry.ts'
import { add, board, exercise, fixture, install, live, pass, pick, run, start, step, use, yes } from '../rulings/legacyBoardHelpers.ts'

test('Severnius grants another access for each complete pair of trashed cards', () => {
  for (const n of [2, 3, 4, 5]) {
    const g = board(), p = install(g, 'severnius_stim_implant')
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    for (let i = 0; i < 3; i++) add(g, 'hostile_takeover', 'deck')
    use(g, p, d => d.phase === 'choice' ? pick(d, String(n), 'R&D') : pass(d))
    assert.equal(g.runner.hand.length, 5 - n)
    assert.equal(g.runner.scored.length, n < 4 ? 2 : 3)
    assert.equal(g.runner.clicks, 3)
  }
})

test('Only the click is a Severnius cost. A short grip is trashed in full before the run', () => {
  for (const n of [0, 1]) {
    const g = board(), p = install(g, 'severnius_stim_implant')
    if (n) add(g, 'sure_gamble')
    const left = add(g, 'project_atlas', 'deck'), first = add(g, 'hostile_takeover', 'deck')
    use(g, p, d => {
      if (positionAt(d).choice.choose !== 'server') return pass(d)
      assert.equal(g.runner.hand.length, 0)
      assert.equal(g.runner.discard.length, n)
      return pick(d, 'R&D')
    })
    assert.equal(g.runner.clicks, 3)
    assert.deepEqual(g.runner.scored, [first])
    assert.equal(g.corp.deck[0], left)
  }
})

test('Severnius retains its original two-card minimum in older saves', () => {
  const g = board(), p = install(g, 'severnius_stim_implant')
  Object.assign(g, { cardPoolVersion: 6 })
  add(g, 'sure_gamble')
  assert.ok(!registry[p.id].abilities!(g, p, 'runner', 'action').some(o => o.exec))
  add(g, 'sure_gamble')
  use(g, p, pass)
  assert.equal(g.runner.hand.length, 0)
  assert.ok(g.flags.success)
})

test('Street Peddler installs Aniccam before trashing any remaining hosted events', () => {
  for (const legacy of [false, true]) {
    const g = board()
    if (legacy) Object.assign(g, { cardPoolVersion: 6 })
    const drawn = add(g, 'wildcat_strike', 'deck')
    const event = add(g, 'sure_gamble', 'deck'), second = add(g, 'daily_casts', 'deck')
    const console = add(g, 'aniccam', 'deck'), p = install(g, 'street_peddler')
    use(g, p, d => {
      if (positionAt(d).choice.choose !== 'install-hosted') return pass(d)
      assert.equal(p.zone, legacy ? 'installed' : 'discard')
      for (const t of [console, event, second]) {
        assert.equal(t.zone, legacy ? 'hosted' : 'other')
        assert.equal(t.faceup, false)
        assert.ok(!g.project('corp').runner.other.some(c => c.id === t.id))
      }
      return pick(d, console)
    })
    assert.equal(console.zone, 'installed')
    assert.equal(g.runner.credits, 28)
    assert.equal(event.zone, 'discard')
    assert.equal(second.zone, 'discard')
    assert.equal(drawn.zone, legacy ? 'deck' : 'hand')
  }
})

test('A Peddler hosting three events can be trashed deliberately without a Smart pause', () => {
  const g = board()
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble', 'deck')
  const p = install(g, 'street_peddler')
  g.active = 'corp'
  const options = cardAbilities(g, 'runner', responseWindow).filter(o => o.id === p.id)
  assert.ok(priorityStop(g, 'runner', 'able', 'response', options, false))
  assert.ok(!priorityStop(g, 'runner', 'smart', 'response', options, false))
  exercise(options[0].exec!(), pass)
  assert.equal(g.runner.discard.length, 4)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.clicks, 4)
})

test('Reclaim installs hardware or a virtual resource from the heap, paying full cost', () => {
  for (const id of ['the_twinning', 'plascrete_carapace']) {
    const g = board(), p = install(g, 'reclaim')
    const cost = add(g, 'corroder'), target = add(g, id, 'discard')
    use(g, p, d => pick(d, target, cost))
    assert.equal(cost.zone, 'discard')
    assert.equal(target.zone, 'installed')
    assert.equal(g.runner.credits, 27)
  }
})

test('Street Peddler may install a program or resource for one credit less', () => {
  for (const id of ['daily_casts', 'corroder']) {
    const g = board(), t = add(g, id, 'deck'), hardware = add(g, 'plascrete_carapace', 'deck')
    const p = install(g, 'street_peddler')
    use(g, p, d => pick(d, t))
    assert.equal(hardware.zone, 'discard')
    assert.equal(t.zone, 'installed')
    assert.equal(g.runner.credits, 31 - t.card.cost!)
  }
})

test('The Artist and Paule’s Café can discount hardware with a program also in the grip', () => {
  for (const id of ['the_artist', 'paules_cafe']) {
    const g = board(), p = install(g, id)
    install(g, 'mr_li')
    const t = add(g, 'plascrete_carapace'), program = add(g, 'corroder')
    if (id === 'paules_cafe') {
      use(g, p, d => pick(d, t))
      assert.equal(t.host, p)
    }
    use(g, p, d => pick(d, t), 1)
    assert.equal(t.zone, 'installed')
    assert.equal(t.counters.power, 4)
    assert.equal(program.zone, 'hand')
    assert.equal(g.runner.credits, id === 'paules_cafe' ? 27 : 28)
  }
})

test('Security Chip boosting a normal breaker does not extend the boost to Cloud breakers', () => {
  const g = board(), p = install(g, 'security_chip')
  const a = install(g, 'gs_shrike_m2'), b = install(g, 'corroder')
  run(g)
  const first = g.strength(a), second = g.strength(b)
  use(g, p, d => pick(d, b, a))
  assert.equal(g.strength(a), first)
  assert.ok(g.strength(b) > second)
  assert.equal(p.zone, 'discard')
})

test('Assimilator can select either a facedown event or hardware, leaving the other untouched', () => {
  for (const trash of [true, false]) {
    const g = board(), p = install(g, 'assimilator')
    const event = add(g, 'sure_gamble'), hardware = add(g, 'plascrete_carapace')
    exercise(g.installFacedown([event, hardware], p))
    use(g, p, d => pick(d, trash ? event : hardware))
    assert.equal(event.zone, trash ? 'discard' : 'installed')
    assert.equal(!!hardware.faceup, !trash)
    assert.equal(hardware.zone, 'installed')
    assert.ok(!hardware.counters.power, 'turning it faceup is not installing it')
    assert.equal(g.runner.credits, 30)
    assert.equal(g.runner.clicks, 2)
  }
})

test('Reopening Street Peddler during the choice and a later install trigger keeps leftovers private', () => {
  let g = fixture()
  g.active = 'runner'
  install(g, 'paige_piper')
  add(g, 'sure_gamble', 'deck')
  add(g, 'aniccam', 'deck')
  add(g, 'corroder', 'deck')
  const p = install(g, 'street_peddler')
  start(g)
  step(g, 'ability', p)
  g = reopen(g)
  const card = g.project('runner').actions.find(a => a.id === 'aniccam')
  assert.ok(card)
  g.apply('runner', card.key)
  g = reopen(g)
  assert.equal(g.runner.discard.length, 1)
  assert.ok(g.project('corp').runner.other.every(c => !c.id))
  const skip = g.project('runner').actions.find(a => a.label === 'Decline')
  assert.ok(skip)
  const before = g.runner.hand.length
  g.apply('runner', skip.key)
  assert.ok(g.rig.some(p => p.id === 'aniccam'))
  assert.equal(g.runner.discard.length, 3)
  assert.equal(g.runner.hand.length, before + 1)
})

test('Capstone draws a card only when the chosen title is already installed', () => {
  for (const matched of [true, false]) {
    const g = board(), p = install(g, 'capstone'), copy = add(g, 'capstone')
    const other = add(g, 'plascrete_carapace'), top = add(g, 'sure_gamble', 'deck')
    const chosen = matched ? copy : other
    use(g, p, d => d.options.some(o => o.card === chosen.uid) ? pick(d, chosen) : pass(d))
    assert.equal(chosen.zone, 'discard')
    assert.equal((matched ? other : copy).zone, 'hand')
    assert.equal(top.zone, matched ? 'hand' : 'deck')
    assert.equal(g.runner.clicks, 3)
  }
})

test('Blockade Runner can shuffle a card already in the grip or one of the three just drawn', () => {
  for (const keepDrawn of [false, true]) {
    const g = board(), p = install(g, 'blockade_runner')
    const held = add(g, 'sure_gamble')
    const drawn = ['corroder', 'daily_casts', 'plascrete_carapace'].map(id => add(g, id, 'deck'))
    const returned = keepDrawn ? held : drawn[1]
    use(g, p, d => pick(d, returned))
    assert.ok(g.runner.deck.includes(returned))
    assert.deepEqual(new Set(g.runner.hand), new Set([held, ...drawn].filter(t => t !== returned)))
    assert.equal(g.runner.clicks, 2)
  }
})

test('Jak Sinclair and Dorm Computer run the chosen server and leave agendas elsewhere untouched', () => {
  for (const id of ['jak_sinclair', 'dorm_computer']) {
    const g = board(), p = install(g, id)
    const rd = add(g, 'project_atlas', 'deck'), archive = add(g, 'hostile_takeover', 'discard')
    if (id === 'jak_sinclair') {
      exercise(g.emit('turnStart'), d => positionAt(d).choice.choose === 'run-server' ? pick(d, 'R&D') : yes(d))
      assert.deepEqual(g.runner.scored, [rd])
      assert.equal(archive.zone, 'discard')
      assert.equal(g.runner.clicks, 4)
    } else {
      use(g, p, d => positionAt(d).choice.choose === 'run-server' ? pick(d, 'Archives') : pass(d))
      assert.deepEqual(g.runner.scored, [archive])
      assert.equal(rd.zone, 'deck')
      assert.equal(p.counters.power, 3)
      assert.equal(g.runner.clicks, 3)
    }
  }
})

test('After an HQ success Maglectric can derez either a remote asset or ice protecting R&D', () => {
  for (const chooseIce of [false, true]) {
    const g = board(), p = install(g, 'maglectric_rapid_748_mod')
    const ice = live(g, 'ice_wall', 'rd'), asset = live(g, 'nico_campaign')
    exercise(g.makeRun('hq'), d => positionAt(d).choice.choose === 'rezzed-card'
      ? pick(d, chooseIce ? ice : asset) : yes(d))
    assert.equal(p.zone, 'discard')
    assert.equal(ice.rezzed, !chooseIce)
    assert.equal(asset.rezzed, chooseIce)
  }
})

test('Climactic Showdown restricts the Corp’s ice trash to the challenged server', () => {
  for (const challengeRD of [true, false]) {
    const g = board(), p = install(g, 'climactic_showdown')
    const rd = install(g, 'ice_wall', 'rd'), archive = install(g, 'ice_wall', 'archives')
    exercise(g.emit('turnStart'), d => pick(d, challengeRD ? 'R&D' : 'Archives', rd, archive))
    assert.equal((challengeRD ? rd : archive).zone, 'discard')
    assert.equal((challengeRD ? archive : rd).zone, 'installed')
    assert.ok(!g.flags.nextMainAccess)
    assert.ok(p.marks.removed)
  }
})

test('Counter Surveillance with one tag steals only the chosen Archives agenda', () => {
  for (const takeAtlas of [true, false]) {
    const g = board(), p = install(g, 'counter_surveillance')
    const atlas = add(g, 'project_atlas', 'discard'), takeover = add(g, 'hostile_takeover', 'discard')
    const secret = install(g, 'ash_2x3zb9cy', 'archives')
    const visible = live(g, 'corporate_troubleshooter', 'archives')
    const target = takeAtlas ? atlas : takeover
    g.runner.tags = 1
    use(g, p, d => {
      const choice = positionAt(d).choice
      if (choice.card !== p.id) return pass(d)
      if (choice.choose === 'access') {
        assert.ok(d.options.some(o => o.label === g.hiddenName(secret)))
        assert.ok(d.options.some(o => o.label.includes(visible.card.title) && o.label.includes(g.hiddenName(visible))))
        assert.ok(!JSON.stringify(d.options).includes(secret.id))
        return pick(d, target.card.title)
      }
      return pick(d, 'Archives', '1')
    })
    assert.deepEqual(g.runner.scored, [target])
    assert.ok(g.corp.discard.includes(takeAtlas ? takeover : atlas))
    assert.equal(g.runner.credits, 29)
  }
})

test('Monolith prevents core damage by trashing the chosen program and keeping the other', () => {
  const g = board()
  install(g, 'monolith')
  const paid = add(g, 'corroder'), kept = add(g, 'gordian_blade')
  exercise(g.damage(1, 'core'), d => positionAt(d).choice.choose === 'prevent-with-program' ? pick(d, paid) : yes(d))
  assert.equal(g.runner.core, 0)
  assert.deepEqual(g.runner.hand, [kept])
  assert.equal(paid.zone, 'discard')
})

test('Boomerang distinguishes two copies of Ice Wall protecting different servers', () => {
  const g = board()
  live(g, 'ice_wall', 'hq')
  const wall = live(g, 'ice_wall', 'rd'), p = add(g, 'boomerang')
  exercise(g.install(p), d => pick(d, wall))
  for (const site of ['hq', 'rd']) {
    exercise(g.makeRun(site), d => {
      const i = d.options.findIndex(o => o.card === p.uid && o.kind !== 'select')
      return d.phase === 'encounter-ice' && i >= 0 ? i : pass(d)
    })
    assert.equal(p.zone, site === 'hq' ? 'installed' : 'discard')
    assert.equal(!!g.flags['success:' + site], site === 'rd')
  }
})

test('Détente can leave an agenda hosted while returning two operations to HQ', () => {
  const g = board(), p = install(g, 'detente')
  const agenda = add(g, 'project_atlas'), first = add(g, 'hedge_fund'), second = add(g, 'biotic_labor')
  for (const t of [agenda, first, second]) g.host(p, t)
  use(g, p, d => positionAt(d).choice.choose === 'select-cards' ? pick(d, first, second) : pass(d))
  assert.deepEqual(g.hosted(p), [agenda])
  assert.deepEqual(new Set(g.corp.hand), new Set([first, second]))
  assert.equal(g.runner.clicks, 3)
})

test('Gachapon keeps three chosen titles and removes the two others after installing', () => {
  const g = board(), p = install(g, 'gachapon')
  const breaker = add(g, 'corroder', 'deck')
  const keep = ['daily_casts', 'sure_gamble', 'gordian_blade'].map(id => add(g, id, 'deck'))
  const remove = ['dirty_laundry', 'mimic'].map(id => add(g, id, 'deck'))
  use(g, p, d => pick(d, breaker, ...keep))
  assert.equal(breaker.zone, 'installed')
  assert.ok(keep.every(t => g.runner.deck.includes(t)))
  assert.ok(remove.every(t => t.marks.removed))
  assert.equal(p.zone, 'discard')
})

test('Severnius and Carnivore can trash two events and keep a breaker in the grip', () => {
  for (const id of ['severnius_stim_implant', 'carnivore']) {
    const g = board(), p = install(g, id)
    const a = add(g, 'legwork'), b = add(g, 'sure_gamble'), kept = add(g, 'corroder')
    if (id === 'severnius_stim_implant') {
      add(g, 'project_atlas', 'deck')
      add(g, 'hostile_takeover', 'deck')
      use(g, p, d => d.phase === 'choice' ? pick(d, '2', a, b, 'R&D') : pass(d))
      assert.equal(g.runner.points, 3)
    } else {
      const ice = add(g, 'ice_wall', 'deck')
      exercise(g.access(ice), d => d.phase === 'access'
        ? d.options.findIndex(o => o.accessSource === p.id)
        : pick(d, a, b))
      assert.equal(ice.zone, 'discard')
    }
    assert.equal(a.zone, 'discard')
    assert.equal(b.zone, 'discard')
    assert.deepEqual(g.runner.hand, [kept])
  }
})

test('Rosetta 2.0 uses the printed cost of the removed program for the install discount', () => {
  const g = board(), p = install(g, 'rosetta_2_0')
  const cheap = install(g, 'corroder'), dear = install(g, 'gordian_blade')
  const next = add(g, 'yog_0', 'deck')
  use(g, p, d => pick(d, dear, next))
  assert.ok(dear.marks.removed)
  assert.equal(cheap.zone, 'installed')
  assert.equal(next.zone, 'installed')
  assert.equal(g.runner.credits, 29)
})
