import assert from 'node:assert/strict'
import test from 'node:test'
import { choiceValue } from '../../engine/api.ts'
import { reservedMemory } from '../../engine/memory.ts'
import { add, exercise, fixture, identity, install, live, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

test('Bad Times can deduct two MU from any mix of unrestricted, Virus and Caïssa memory', () => {
  for (const [virus, caissa] of [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [2, 0]]) {
    const g = fixture()
    install(g, 'deep_red')
    install(g, 'memstrips')
    g.runner.tags = 1
    exercise(g.play(add(g, 'bad_times')), d =>
      d.options.findIndex(o => o[choiceValue] === virus + '/' + caissa))
    assert.equal(reservedMemory(g, 'virus'), 3 - virus)
    assert.equal(reservedMemory(g, 'caissa'), 3 - caissa)
    assert.equal(g.maxMemory(), 4 - (2 - virus - caissa))
  }
})

test('Reanimation of a liability on a remote avoids the bad publicity for an ordinary piece of ice', () => {
  for (const liability of [true, false]) {
    const g = fixture()
    const a = add(g, 'grubber', 'discard'), b = add(g, 'palisade', 'discard')
    const q = liability ? a : b
    g.corp.credits = 20
    const op = add(g, 'reanimation_protocol')
    exercise(g.play(op), d => pick(d, q, /new remote/i))
    assert.equal(q.zone, 'installed')
    assert.ok(q.rezzed)
    assert.equal((liability ? b : a).zone, 'discard')
    assert.equal(g.corp.badPub, liability ? 0 : 1)
    assert.equal(g.corp.credits, 20 - op.card.cost!)
  }
})

test('Product Recall pays the trash cost of the chosen asset or upgrade and leaves the other rezzed', () => {
  for (const asset of [true, false]) {
    const g = fixture()
    const a = live(g, 'pad_campaign'), b = live(g, 'ash_2x3zb9cy', a.server)
    const q = asset ? a : b
    const op = add(g, 'product_recall')
    exercise(g.play(op), d => pick(d, q))
    assert.equal(g.corp.credits, 5 - op.card.cost! + (asset ? 4 : 3))
    assert.equal(q.zone, 'discard')
    assert.ok((asset ? b : a).rezzed)
  }
})

test('Scapenet can remove a Virtual resource or a chip, keeping the other out of the heap', () => {
  for (const virtual of [true, false]) {
    const g = fixture()
    const a = install(g, 'the_turning_wheel'), b = install(g, 'akamatsu_mem_chip')
    const q = virtual ? a : b
    g.flags.lastSuccess = 1
    exercise(g.play(add(g, 'scapenet')), d => pick(d, q))
    assert.ok(q.marks.removed)
    assert.ok(!g.runner.discard.includes(q))
    assert.equal((virtual ? b : a).zone, 'installed')
  }
})

test('Retribution and Power Shutdown can trash either programs or hardware with appropriate cost limits', () => {
  for (const id of ['retribution', 'power_shutdown']) {
    for (const [amount, chooseHardware] of [[1, true], [2, true], [2, false]] as const) {
      const g = fixture()
      const hardware = install(g, 'akamatsu_mem_chip'), program = install(g, 'corroder')
      g.runner.tags = 1
      g.flags.lastRuns = 1
      const top = g.corp.deck.slice(0, amount)
      exercise(g.play(add(g, id)), d => {
        if (id === 'power_shutdown' && d.options.some(o => o.card === hardware.uid)) {
          assert.equal(d.side, 'runner')
          assert.equal(d.options.some(o => o.card === program.uid), amount >= 2)
        }
        return pick(d, chooseHardware ? hardware : program, String(amount))
      })
      assert.equal(hardware.zone, chooseHardware ? 'discard' : 'installed')
      assert.equal(program.zone, !chooseHardware ? 'discard' : 'installed')
      assert.ok(top.every(t => t.zone === (id === 'power_shutdown' ? 'discard' : 'deck')))
    }
  }
})

test('Restore and Trust Operation can reveal an agenda or rez another card, with different costs and fates for copies', () => {
  for (const id of ['restore', 'trust_operation']) {
    for (const agenda of [true, false]) {
      const g = fixture()
      g.corp.credits = 20
      g.runner.tags = 1
      const a = add(g, 'project_atlas', 'discard'), b = add(g, 'pad_campaign', 'discard')
      const q = agenda ? a : b, copy = add(g, q.id, 'discard')
      const op = add(g, id)
      exercise(g.play(op), d => pick(d, q, /new remote/i))
      assert.equal(q.zone, 'installed')
      assert.equal(!!q.rezzed, !agenda)
      if (agenda) assert.ok(g.project('runner').log.some(line => line.includes(a.card.title)))
      assert.equal(g.corp.credits, 20 - op.card.cost! - (!agenda && id === 'restore' ? b.card.cost! : 0))
      assert.equal(!!copy.marks.removed, id === 'restore')
      assert.equal((agenda ? b : a).zone, 'discard')
    }
  }
})

test('Big Deal opens a score window only if the target can be scored after the four advancements', () => {
  for (const goal of ['scorable', 'short', 'runner']) {
    const g = fixture()
    g.corp.credits = 25
    const scorable = install(g, 'project_atlas', 'new'), short = install(g, 'priority_requisition', 'new')
    const rig = install(g, 'akamatsu_mem_chip')
    const op = add(g, 'big_deal')
    const q = goal === 'short' ? short : goal === 'runner' ? rig : scorable
    exercise(g.play(op), d => pick(d, q, 'Yes'))
    assert.equal(g.corp.scored.includes(scorable), goal === 'scorable')
    assert.equal(short.counters.advancement ?? 0, goal === 'short' ? 4 : 0)
    assert.equal(rig.counters.advancement ?? 0, goal === 'runner' ? 4 : 0)
    assert.ok(op.marks.removed)
    assert.equal(g.corp.clicks, 0)
  }
})

for (const id of ['fast_break', 'priority_construction', 'psychokinesis', 'saraswati_mnemonics_endless_exploration']) {
  test(id + ' can use a new remote or the existing protected server', () => {
    for (const create of [true, false]) {
      const g = fixture()
      g.corp.credits = 20
      g.corp.clicks = 3
      g.addToScore(add(g, 'hostile_takeover'), 'runner')
      const guard = install(g, 'palisade', 'new')
      const card = add(g, id === 'priority_construction' ? 'ice_wall' : 'project_atlas', id === 'psychokinesis' ? 'deck' : 'hand')
      const site = create ? /new remote/i : /server 1/i
      if (id.startsWith('saraswati')) use(g, identity(g, id), d => pick(d, card, site))
      else exercise(g.play(add(g, id)), d => pick(d, card, site))
      assert.equal(card.zone, 'installed')
      assert.equal(card.server === guard.server, !create)
      assert.equal(g.servers.length, create ? 5 : 4)
      assert.equal(card.counters.advancement ?? 0, id === 'priority_construction' ? 3 : id.startsWith('saraswati') ? 1 : 0)
      if (id === 'priority_construction') assert.equal(g.corp.credits, 19)
    }
  })
}

test('Secure and Protect can cover any central and the discount never exceeds its install cost', () => {
  for (const site of ['hq', 'rd', 'archives']) {
    const g = fixture()
    g.corp.clicks = 3
    for (let i = 0; i < 4; i++) install(g, 'palisade', 'hq')
    const ice = add(g, 'ice_wall', 'deck')
    const op = add(g, 'secure_and_protect')
    exercise(g.play(op), d => {
      if (d.options.some(o => o.card === ice.uid)) return pick(d, ice)
      if (d.options.some(o => o.mode === 'decline')) return pass(d)
      return pick(d, site === 'hq' ? /HQ/ : site === 'rd' ? /R&D/ : /Archives/)
    })
    assert.equal(ice.server, site)
    assert.equal(g.corp.credits, 5 - op.card.cost! - Number(site === 'hq'))
  }
})

test('Foxfire can trash Link hardware or a Virtual resource, but skips an ordinary program', () => {
  for (const link of [true, false]) {
    const g = fixture()
    const chip = install(g, 'dyson_mem_chip'), wheel = install(g, 'the_turning_wheel')
    const prog = install(g, 'corroder')
    exercise(g.play(add(g, 'foxfire')), d => {
      assert.ok(!d.options.some(o => o.card === prog.uid))
      return pick(d, link ? chip : wheel)
    })
    assert.equal(chip.zone, link ? 'discard' : 'installed')
    assert.equal(wheel.zone, link ? 'installed' : 'discard')
  }
})

test('Restoring Face can reveal and trash a sysop, executive or clone before removing bad publicity', () => {
  for (const id of ['bernice_mai', 'drago_ivanov', 'charlotte_cacador']) {
    const g = fixture()
    const staff = ['bernice_mai', 'drago_ivanov', 'charlotte_cacador'].map(name => install(g, name, 'new'))
    const q = staff.find(t => t.id === id)!
    g.corp.badPub = 3
    exercise(g.play(add(g, 'restoring_face')), d => pick(d, q, '2'))
    assert.equal(q.zone, 'discard')
    assert.ok(g.project('runner').log.some(line => line.includes(q.card.title)))
    assert.equal(g.corp.badPub, 1)
    assert.ok(staff.every(t => t === q || t.zone === 'installed'))
  }
})

test('Ad Blitz installs and rezzes ice advertisements and upgrades as well as assets', () => {
  for (const type of ['ice', 'asset', 'upgrade']) {
    const g = fixture()
    g.corp.clicks = 3
    g.corp.credits = 15
    const ads = [add(g, 'pop_up_window'), add(g, 'pad_campaign', 'discard'), add(g, 'product_placement')]
    const q = ads.find(t => t.card.type === type)!
    exercise(g.play(add(g, 'ad_blitz')), d => d.prompt?.includes('how many') ? 1 : pick(d, q, /New remote/i))
    assert.equal(g.corp.credits, 14 - q.card.cost!)
    assert.equal(q.zone, 'installed')
    assert.ok(q.rezzed)
    assert.equal(g.servers.at(-1)?.ice.includes(q), type === 'ice')
    assert.equal(g.installed('corp').length, 1)
  }
})

test('Touch-ups can stop after one selection without shuffling the other eligible card into the stack', () => {
  const g = fixture()
  const q = install(g, 'ice_wall', 'hq')
  const a = add(g, 'mimic'), b = add(g, 'corroder')
  const before = g.runner.hand.length
  g.corp.clicks = 3
  exercise(g.play(add(g, 'touch_ups')), d => pick(d, q, 'Program', 'Shuffle 1', a.card.title))
  assert.equal(q.counters.advancement, 2)
  assert.equal(a.zone, 'deck')
  assert.equal(b.zone, 'hand')
  assert.equal(g.runner.hand.length, before - 1)
})

test('Peer Review shows the Runner only the HQ cards the Corp did not conceal', () => {
  const g = fixture()
  const hidden = add(g, 'project_atlas'), visible = add(g, 'archer')
  const op = add(g, 'peer_review')
  exercise(g.play(op), d => d.options.some(o => o.mode === 'decline') ? pass(d) : pick(d, hidden))
  const log = g.project('runner').log
  assert.ok(log.some(line => line.includes(visible.card.title)))
  assert.ok(!log.some(line => line.includes(hidden.card.title)))
  assert.equal(hidden.zone, 'hand')
  assert.equal(g.corp.credits, 5 + 7 - op.card.cost!)
})

test('Replanting can leave the returned card in HQ and install two different cards', () => {
  const g = fixture()
  g.corp.clicks = 3
  const keep = live(g, 'ice_wall', 'rd'), back = live(g, 'pad_campaign')
  const a = add(g, 'hostile_takeover'), b = add(g, 'project_atlas')
  exercise(g.play(add(g, 'replanting')), d => pick(d, a, b, back, /new remote/i))
  assert.equal(back.zone, 'hand')
  assert.ok(keep.rezzed)
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'installed')
  assert.notEqual(a.server, b.server)
})

test('Threat Assessment returns only the targeted Runner card to the top of the stack', () => {
  for (const program of [true, false]) {
    const g = fixture()
    g.flags.lastTrash = 1
    const a = install(g, 'corroder'), b = install(g, 'kati_jones')
    const target = program ? a : b
    exercise(g.play(add(g, 'threat_assessment')), d => pick(d, target, /Top of stack/i))
    assert.equal(g.runner.deck[0], target)
    assert.equal((program ? b : a).zone, 'installed')
    assert.equal(g.runner.tags, 0)
  }
})

test('Realloc leaves the third ice rezzed and refunds only the two selected printed costs', () => {
  for (const expensive of [true, false]) {
    const g = fixture()
    g.corp.clicks = 3
    const first = live(g, 'diviner', 'rd'), cheap = live(g, 'ice_wall', 'hq'), costly = live(g, 'palisade', 'archives')
    const second = expensive ? costly : cheap, op = add(g, 'realloc')
    exercise(g.play(op), d => pick(d, first, second))
    assert.ok(!first.rezzed && !second.rezzed)
    assert.ok((expensive ? cheap : costly).rezzed)
    assert.equal(g.corp.credits, 5 - op.card.cost! + first.card.cost! + second.card.cost!)
  }
})

test('Hangeki lets the Runner steal only the agenda the Corp chose to offer for access', () => {
  for (const first of [true, false]) {
    const g = fixture()
    const a = install(g, 'hostile_takeover', 'new'), b = install(g, 'project_atlas', 'new')
    g.flags.lastTrash = 1
    const op = add(g, 'hangeki')
    exercise(g.play(op), d => pick(d, first ? a : b, 'Access'))
    assert.deepEqual(g.runner.scored, [first ? a : b])
    assert.equal((first ? b : a).zone, 'installed')
    assert.ok(op.marks.removed)
  }
})

test('Hansei Review lets the Corp choose which HQ card goes to Archives after earning ten credits', () => {
  for (const agenda of [true, false]) {
    const g = fixture()
    const a = add(g, 'project_atlas'), b = add(g, 'archer')
    const op = add(g, 'hansei_review')
    exercise(g.play(op), d => {
      assert.equal(g.corp.credits, 5 - op.card.cost! + 10)
      return pick(d, agenda ? a : b)
    })
    assert.equal(a.zone, agenda ? 'discard' : 'hand')
    assert.equal(b.zone, agenda ? 'hand' : 'discard')
  }
})

test('Self-Growth Program returns exactly two of three installed cards to the grip', () => {
  for (const program of [true, false]) {
    const g = fixture()
    const first = install(g, 'kati_jones'), chip = install(g, 'akamatsu_mem_chip'), breaker = install(g, 'corroder')
    g.runner.tags = 1
    exercise(g.play(add(g, 'self_growth_program')), d => pick(d, first, program ? breaker : chip))
    assert.equal(first.zone, 'hand')
    assert.equal(chip.zone, program ? 'installed' : 'hand')
    assert.equal(breaker.zone, program ? 'hand' : 'installed')
    assert.equal(g.runner.tags, 1)
  }
})
