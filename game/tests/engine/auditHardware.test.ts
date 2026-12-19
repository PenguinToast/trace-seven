import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { choiceValue, type Decision } from '../../engine/api.ts'
import { distinguishCombinedModes, pricedChoice } from '../../engine/choices.ts'
import { cards } from '../../catalog.ts'
import { hostingData } from '../../engine/hostingData.ts'
import { link } from '../../engine/cards/shared/events.ts'
import { runCosts } from '../../engine/run.ts'
import {
  board,
  agenda,
  add,
  identity,
  exercise,
  live,
  install,
  use,
  run,
  pick,
  pass,
  yes,
  fixture,
  start,
  step,
} from '../rulings/legacyBoardHelpers.ts'

for (const id of [
  'forger',
  'llds_memory_diamond',
  'polyhistor',
  'reflection',
  'sports_hopper',
  'the_toolbox',
  'security_nexus',
]) {
  test(id + ' contributes printed link until it leaves play', () => {
    const g = board(),
      n = link(g),
      p = install(g, id)
    assert.equal(link(g), n + (id === 'the_toolbox' ? 2 : 1))
    if (id === 'reflection') assert.equal(g.maxMemory(), 5)
    exercise(g.trash(p))
    assert.equal(link(g), n)
  })
}

test('Obelus counts removable and additional tags toward grip size', () => {
  const g = board()
  install(g, 'obelus')
  g.runner.tags = 2
  assert.equal(g.handSize('runner'), 7)
  identity(g, 'acme_consulting_the_truth_you_need')
  const ice = live(g, 'ice_wall', 'rd')
  run(g).ice = ice
  assert.equal(g.handSize('runner'), 8)
})
for (const id of ['brain_cage', 'skulljack', 'net_ready_eyes']) {
  test(id + ' inflicts its damage at installation', () => {
    const g = board()
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    install(g, id)
    assert.equal(g.runner.hand.length, id === 'net_ready_eyes' ? 1 : 2)
    assert.equal(g.runner.core, id === 'net_ready_eyes' ? 0 : 1)
  })
}

test('Titanium Ribs lets the Runner choose exactly which cards suffer later damage', () => {
  const g = board()
  for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
  install(g, 'titanium_ribs')
  const keep = add(g, 'stimhack'),
    lose = add(g, 'diesel')
  let chosen = false
  exercise(g.damage(1, 'net', g.corp.identity), d => {
    if (d.options.some(o => o.card === lose.uid)) {
      chosen = true
      return pick(d, lose)
    }
    return pass(d)
  })
  assert.ok(chosen)
  assert.equal(lose.zone, 'discard')
  assert.equal(keep.zone, 'hand')
})
test('Trashing Bookmark returns all stored cards without spending a click', () => {
  const g = board(),
    p = install(g, 'bookmark'),
    a = add(g, 'sure_gamble'),
    b = add(g, 'diesel')
  g.host(p, a, false)
  g.host(p, b, false)
  const clicks = g.runner.clicks
  use(g, p, pass, 2)
  assert.equal(g.runner.clicks, clicks)
  assert.deepEqual([a.zone, b.zone, p.zone], ['hand', 'hand', 'discard'])
})
test('Flip Switch can remove a tag during the Runner turn without a run', () => {
  const g = board(),
    p = install(g, 'flip_switch')
  g.runner.tags = 2
  use(g, p)
  assert.equal(g.runner.tags, 1)
  assert.equal(p.zone, 'discard')
})
test('Friday Chip gains a virus when the Runner trashes a Corp card', () => {
  const g = board(),
    p = install(g, 'friday_chip'),
    t = install(g, 'pad_campaign', 'new')
  exercise(g.trash(t, true), yes)
  assert.equal(p.counters.virus, 1)
})
test('Mâché trades three power counters for one draw', () => {
  const g = board(),
    p = install(g, 'mache'),
    t = add(g, 'sure_gamble', 'deck')
  p.counters.power = 4
  use(g, p)
  assert.equal(p.counters.power, 1)
  assert.equal(t.zone, 'hand')
})
test('Mind’s Eye charges only on successful R&D runs', () => {
  const g = board(),
    p = install(g, 'minds_eye')
  for (const server of ['hq', 'rd']) {
    run(g).server = server
    exercise(g.emit('success'), yes)
    assert.equal(p.counters.power || 0, +(server === 'rd'))
  }
})
test('Pennyshaver loads on success and adds one more credit before cashing out', () => {
  const g = board(),
    p = install(g, 'pennyshaver')
  run(g)
  exercise(g.emit('success'))
  assert.equal(p.counters.credit, 1)
  g.run = undefined
  const before = g.runner.credits
  use(g, p)
  assert.equal(g.runner.credits, before + 2)
  assert.equal(p.counters.credit || 0, 0)
})
test('Reflection reveals a random HQ card on jack out without moving it', () => {
  const g = board(),
    t = add(g, 'hedge_fund')
  install(g, 'reflection')
  run(g)
  exercise(g.jackOut())
  assert.ok(g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(t.id)))
  assert.equal(t.zone, 'hand')
})
test('Spinal Modem credits fund icebreaker abilities exclusively', () => {
  const g = board(),
    p = install(g, 'spinal_modem'),
    b = install(g, 'corroder')
  g.runner.credits = 0
  assert.equal(g.money('runner', 'ability', b), 2)
  assert.equal(g.money('runner', 'trace'), 0)
  assert.equal(g.money('runner', 'ability', p), 0)
})
test('Respirocytes draws at the beginning of a turn with an empty grip', () => {
  const g = board()
  add(g, 'sure_gamble')
  const p = install(g, 'respirocytes')
  assert.equal(p.counters.power, 1)
  exercise(g.trash(g.runner.hand[0]))
  assert.equal(g.runner.hand.length, 0)
  const top = add(g, 'diesel', 'deck')
  ++g.serial
  exercise(g.emit('turnStart'), yes)
  assert.equal(top.zone, 'hand')
  assert.equal(p.counters.power, 2)
})
test('A failed Security Nexus trace bypasses the encountered ice', () => {
  const g = board('sunny_lebeau_security_specialist')
  install(g, 'security_nexus')
  const t = live(g, 'ice_wall', 'rd')
  const r = run(g)
  r.ice = t
  g.corp.credits = 0
  exercise(g.emit('encounter', t), d => pick(d, '2₡', 'Yes'))
  assert.equal(r.flags.bypass, 1)
  assert.equal(g.runner.tags, 0)
})
test('Silhouette can expose on HQ success, paying Zamba without rezzing the target', () => {
  const g = board('silhouette_stealth_operative'),
    target = install(g, 'pad_campaign', 'new')
  install(g, 'zamba')
  const before = g.runner.credits
  run(g).server = 'hq'
  g.flags['success:hq'] = 1
  exercise(g.emit('success'), d => pick(d, target, 'Yes'))
  assert.equal(g.runner.credits, before + 1)
  assert.equal(!!target.rezzed, false)
  g.flags['success:hq'] = 2
  exercise(g.emit('success'), d => pick(d, target, 'Yes'))
  assert.equal(g.runner.credits, before + 1)
})
test('Azmari gains two credits only for the first event after naming Event', () => {
  const g = board()
  identity(g, 'azmari_edtech_shaping_the_future')
  g.active = 'corp'
  exercise(g.emit('turnEnd'), d => pick(d, 'Event'))
  g.active = 'runner'
  const before = g.corp.credits
  for (let i = 0; i < 2; i++) {
    exercise(g.play(add(g, 'sure_gamble')))
    assert.equal(g.corp.credits, before + 2)
  }
})
test('Personal Evolution inflicts net damage when an agenda is stolen', () => {
  const g = board()
  identity(g, 'jinteki_personal_evolution')
  const a = add(g, 'hostile_takeover'),
    b = add(g, 'sure_gamble')
  run(g).server = 'hq'
  exercise(g.access(a), yes)
  assert.equal(b.zone, 'discard')
  assert.equal(g.runner.core, 0)
})
test('Replicating Perfection bars remote runs until a central run begins, even without success', () => {
  const g = board()
  identity(g, 'jinteki_replicating_perfection')
  assert.equal(runCosts(g, 'rd').fee, 0)
  assert.equal(runCosts(g, 'remote1').fee, Infinity)
  g.flags['ran:rd'] = 1
  assert.equal(runCosts(g, 'remote1').fee, 0)
})
test('New Angeles Sol can play a current from Archives after scoring', () => {
  const g = board()
  identity(g, 'new_angeles_sol_your_news')
  const c = add(g, 'surveillance_sweep', 'discard')
  exercise(g.score(agenda(g, 'hostile_takeover')), d => pick(d, c, 'Yes'))
  assert.equal(c.zone, 'other')
})
test('Sportsmetal can draw two cards after scoring', () => {
  const g = board()
  identity(g, 'sportsmetal_go_big_or_go_home')
  const a = agenda(g, 'hostile_takeover'),
    n = g.corp.hand.length
  exercise(g.score(a), d => pick(d, /Draw/))
  assert.equal(g.corp.hand.length, n + 2)
})
for (const [id, count] of [
  ['nbn_making_news', 2],
  ['weyland_consortium_because_we_built_it', 1],
] as const) {
  test(id + ' refills recurring credits when its turn begins', () => {
    const g = fixture(),
      p = identity(g, id)
    start(g)
    assert.equal(p.counters.credit, count)
  })
}

test('GameDRAGON Pro can begin attached to a non-AI breaker in a custom position', () => {
  const { hosts } = hostingData(cards, {
    gamedragon_pro: registry.gamedragon_pro,
    corroder: registry.corroder,
    crypsis: registry.crypsis,
  })
  assert.ok(hosts.corroder?.cards?.includes('gamedragon_pro'))
  assert.ok(!hosts.crypsis?.cards?.includes('gamedragon_pro'))
})
test('Knobkierie reserves three memory for viruses only', () => {
  const g = board()
  install(g, 'knobkierie')
  for (const id of ['datasucker', 'imp', 'medium']) install(g, id)
  assert.equal(g.memory(), 0)
  install(g, 'corroder')
  assert.equal(g.memory(), 1)
  install(g, 'datasucker')
  assert.equal(g.memory(), 2)
})
test('Dorm Computer prohibits the cost of taking a tag to pass Funhouse', () => {
  const g = board(),
    p = install(g, 'dorm_computer'),
    t = live(g, 'funhouse', 'rd'),
    r = run(g)
  r.ice = t
  r.source = p
  exercise(registry.funhouse.encounter!(g, t), () => assert.fail('cannot offer taking a tag as a cost'))
  assert.ok(r.ended)
  assert.equal(g.runner.tags, 0)
})

test('Navi Mumbai blocks paid non-breaker abilities but not E3’s conditional break', () => {
  const g = board()
  install(g, 'e3_feedback_implants')
  install(g, 'mimic')
  live(g, 'rototurret', 'hq')
  live(g, 'navi_mumbai_city_grid', 'hq')
  const before = g.runner.credits
  let paid = false
  exercise(g.makeRun('hq'), d => {
    if (d.phase === 'encounter-ice' && !paid && d.options.some(o => /^Break 1/.test(o.label))) {
      paid = true
      return pick(d, /^Break 1/)
    }
    return yes(d)
  })
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(g.runner.credits, before - 2)
})

for (const c of Object.values(cards).filter(c => c.formats.includes('unlimited') && c.subtypes.includes('console'))) {
  test(c.id + ' replaces a different console but leaves ordinary hardware installed', () => {
    const g = board(),
      kept = install(g, 'akamatsu_mem_chip'),
      old = install(g, c.id === 'pennyshaver' ? 'desperado' : 'pennyshaver')
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    const p = install(g, c.id)
    assert.equal(p.zone, 'installed')
    assert.equal(old.zone, 'discard')
    assert.equal(kept.zone, 'installed')
  })
}

test('Mū Safecracker needs two stealth credits for R&D even with a full credit pool', () => {
  const g = board()
  install(g, 'mu_safecracker')
  const source = install(g, 'mantle'),
    before = g.runner.credits
  for (const n of [1, 2]) {
    const r = run(g)
    source.counters.credit = n
    exercise(g.emit('success'), yes)
    assert.equal(r.flags['bonus:rd'] || 0, n === 2 ? 1 : 0)
    assert.equal(source.counters.credit, n === 2 ? 0 : 1)
    assert.equal(g.runner.credits, before)
  }
})

test('Bookmark and Spy Camera keep click and trash actions distinct in the same window', () => {
  const g = fixture(),
    b = install(g, 'bookmark'),
    camera = install(g, 'spy_camera')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('corp').decision === 'corp') step(g, 'select')
  while (g.project('runner').phase !== 'action') step(g, 'continue')
  assert.equal(new Set(g.menu()).size, g.menu().length)
  const actions = g.project('runner').actions
  assert.equal(actions.filter(o => o.card === camera.uid).length, 2)
  const choices = actions.filter(o => o.card === b.uid)
  assert.equal(choices.length, 3)
  const trash = choices.find(o => o.abilityMode === 'trash-retrieve')
  assert.ok(trash)
  const clicks = g.runner.clicks
  g.apply('runner', trash.key)
  assert.equal(b.zone, 'discard')
  assert.equal(g.runner.clicks, clicks)
  assert.equal(camera.zone, 'installed')
})

test('A merged pre-v5 Spy Camera offer keeps both rule identities when click and paid buttons trade places', () => {
  const g = board(), camera = install(g, 'spy_camera')
  const old = registry.spy_camera.abilities!(g, camera, 'runner', 'action').map(o => ({
    ...o, id: camera.id, card: camera.uid, [choiceValue]: undefined,
  }))
  assert.equal(old.length, 2)
  // Each sub-menu offered one action, so both used the original unnamed value.
  function merge(reversed: boolean) {
    const options = old.map(o => ({ ...o }))
    const d: Decision = { side: 'runner', phase: 'action', options: reversed ? options.reverse() : options }
    distinguishCombinedModes(d)
    return Object.fromEntries(d.options.map(o => [o.abilityMode!, pricedChoice(d, o)]))
  }
  assert.deepEqual(merge(true), merge(false))
})
