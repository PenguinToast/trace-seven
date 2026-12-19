import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import {
  identity,
  add,
  fixture,
  exercise,
  install,
  live,
  pass,
  pick,
  run,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('Divide and Conquer resumes HQ and R&D after Archives without accessing their roots', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  for (const t of g.corp.hand.slice()) g.move(t, 'deck')
  add(g, 'offworld_office')
  add(g, 'offworld_office', 'deck')
  install(g, 'intake', 'rd')
  install(g, 'forced_connection', 'hq')
  const event = add(g, 'divide_and_conquer')
  step(g, 'credit')
  step(g, 'play', event)
  for (let i = 0; i < 18 && g.run; i++) {
    const actions = g.project(g.actingSeat).actions
    const action = actions.find(a => a.kind === 'continue') ?? actions[0]
    g.apply(g.actingSeat, action.key)
    g = reopen(g)
  }
  assert.equal(g.runner.scored.length, 2)
  assert.ok(!g.flags.traces)
})

test('NRDB 330 · Patchwork enables an otherwise unaffordable event, once per turn, by trashing from grip', () => {
  const g = fixture()
  start(g)
  install(g, 'patchwork')
  const t = add(g, 'sure_gamble'),
    q = add(g, 'corroder')
  g.runner.credits = 3
  assert.ok(g.canPlay(t))
  exercise(g.play(t), d => pick(d, q))
  assert.equal(q.zone, 'discard')
  assert.equal(g.runner.credits, 9)
  g.runner.credits = 3
  const z = add(g, 'gordian_blade')
  assert.ok(!g.canInstall(z))
  g.serial++
  exercise(g.install(z))
  assert.equal(z.zone, 'installed')
  assert.equal(g.runner.credits, 1)
})

test('Guinea Pig and District 99 count a multi-card trash once and return a faction card', () => {
  const g = fixture()
  start(g)
  identity(g, 'noise_hacker_extraordinaire')
  const q = install(g, 'district_99')
  const b = add(g, 'corroder'),
    p = add(g, 'guinea_pig')
  exercise(g.play(p))
  assert.equal(g.runner.hand.length, 0)
  assert.equal(q.counters.power, 1)
  q.counters.power = 3
  g.runner.clicks = 4
  use(g, q, d => pick(d, b))
  assert.equal(b.zone, 'hand')
})

test('Hijacked Router, Bankroll and Paragon resolve successful run income and optional bottoming', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'hijacked_router'),
    b = install(g, 'bankroll'),
    r = install(g, 'paragon')
  g.corp.credits = 8
  install(g, 'pad_campaign', 'new')
  assert.equal(g.corp.credits, 7)
  const top = g.runner.deck[0],
    n = g.runner.credits
  exercise(registry[r.id].on!.success(g, r))
  assert.equal(g.runner.deck.at(-1), top)
  exercise(registry[p.id].on!.success(g, p))
  assert.equal(g.corp.credits, 4)
  exercise(registry[b.id].on!.success(g, b))
  use(g, b)
  assert.equal(b.zone, 'discard')
  assert.equal(g.runner.credits, n + 2)
})

test('Liza draws before taking a tag, and Thunder grants a discounted install on the first escape', () => {
  const g = fixture()
  start(g)
  const p = identity(g, 'liza_talking_thunder_prominent_legislator'),
    q = install(g, 'thunder_art_gallery')
  const n = g.runner.hand.length
  exercise(registry[p.id].on!.success(g, p))
  assert.equal(g.runner.hand.length, n + 2)
  assert.equal(g.runner.tags, 1)
  const t = add(g, 'corroder'),
    credits = g.runner.credits
  exercise(g.emit('removeTag'), d => pick(d, t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, credits - 1)
  exercise(g.emit('avoidedTag'))
  assert.ok(!registry[q.id].when!.avoidedTag(g, q))
})

test('Algernon takes two credits and expires without a successful run; Office Supplies can draw', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'algernon')
  const c = g.runner.credits,
    n = g.runner.clicks
  exercise(registry[p.id].on!.turnStart(g, p))
  assert.equal(g.runner.credits, c - 2)
  assert.equal(g.runner.clicks, n + 1)
  const cards = g.runner.hand.length
  exercise(registry.office_supplies.play!(g, add(g, 'office_supplies')), d => pick(d, /Draw/))
  assert.equal(g.runner.hand.length, cards + 5)
  g.active = 'runner'
  exercise(g.emit('turnEnd'))
  assert.equal(p.zone, 'discard')
})

test('DJ Fenris gains a hosted identity’s ability and removes it when trashed', () => {
  const g = fixture()
  start(g)
  identity(g, 'noise_hacker_extraordinaire')
  const dj = add(g, 'dj_fenris'),
    before = g.maxMemory()
  exercise(g.install(dj, undefined, Infinity), d => pick(d, /Chaos Theory/))
  const guest = g.hosted(dj)[0]
  assert.equal(guest.id, 'chaos_theory_wunderkind')
  assert.equal(g.maxMemory(), before + 1)
  exercise(g.trash(dj))
  assert.ok(guest.marks.removed)
  assert.equal(g.maxMemory(), before)
})

test('Reboot installs from heap facedown; Labor Rights can recycle its own milled cards', () => {
  const g = fixture()
  start(g)
  g.runner.credits = 35
  const trash = add(g, 'corroder', 'discard'),
    reboot = add(g, 'reboot')
  exercise(g.play(reboot), d => (d.options.some(a => a.card === trash.uid) ? pick(d, trash) : pass(d)))
  assert.equal(trash.zone, 'installed')
  assert.ok(!trash.faceup)
  assert.ok(reboot.marks.removed)
  const labor = add(g, 'labor_rights')
  exercise(g.play(labor))
  assert.equal(g.runner.discard.length, 0)
  assert.ok(labor.marks.removed)
})

test('Crowdfunding pays three times, expires and can reinstall after the third successful run', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'crowdfunding')
  const n = g.runner.credits,
    size = g.runner.hand.length
  for (let i = 0; i < 3; i++) exercise(registry[p.id].on!.turnStart(g, p))
  assert.equal(g.runner.credits, n + 3)
  assert.equal(g.runner.hand.length, size + 1)
  assert.equal(p.zone, 'discard')
  g.flags.success = 3
  g.active = 'runner'
  exercise(g.emit('turnEnd'))
  assert.equal(p.zone, 'installed')
})

test('Watch the World Burn removes later copies after its run is over', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'watch_the_world_burn'),
    q = live(g, 'pad_campaign')
  live(g, 'pad_campaign')
  const site = q.server
  exercise(g.play(p), d =>
    d.options.some(o => o.server === site) ? d.options.findIndex(o => o.server === site) : pass(d),
  )
  assert.ok(q.marks.removed)
  const again = add(g, 'pad_campaign', 'deck')
  exercise(g.access(again))
  assert.ok(again.marks.removed)
})

test('Akiko increases R&D access on a tie, and Insight reopens a private Corp ordering before reveal', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const p = identity(g, 'akiko_nisei_head_case')
  const r = run(g)
  exercise(registry[p.id].on!.breach(g, p))
  assert.equal(r.extra, 1)
  g.run = undefined
  const t = add(g, 'insight')
  step(g, 'credit')
  step(g, 'play', t)
  g.apply('corp', g.project('corp').actions[0].key)
  g = reopen(g)
  for (let i = 0; i < 6 && g.actingSeat === 'corp'; i++) g.apply('corp', g.project('corp').actions[0].key)
  assert.ok(g.runner.discard.some(p => p.id === 'insight'))
})

test('A grip trash interrupts Guinea Pig for District 99 and restores before income', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  install(g, 'district_99')
  add(g, 'corroder')
  const p = add(g, 'guinea_pig')
  step(g, 'credit')
  step(g, 'play', p)
  assert.equal(g.decisionState().choice.choose, 'optional-reward')
  const n = g.runner.credits
  g = reopen(g)
  g.apply('runner', g.project('runner').actions[0].key)
  assert.equal(g.runner.credits, n + 10)
})

test('Sportsmetal can draw on a steal, and Fast Break installs several cards in one remote', () => {
  const g = fixture()
  start(g)
  const id = identity(g, 'sportsmetal_go_big_or_go_home'),
    hand = g.corp.hand.length
  exercise(registry[id.id].on!.steal(g, id), d => pick(d, /Draw/))
  assert.equal(g.corp.hand.length, hand + 2)
  for (let i = 0; i < 2; i++) g.addToScore(add(g, 'offworld_office'), 'runner')
  const q = add(g, 'pad_campaign'),
    ice = add(g, 'eli_1_0'),
    op = add(g, 'fast_break')
  live(g, 'melange_mining_corp')
  exercise(registry[op.id].play!(g, op), d => pick(d, q, ice, 'New remote', '1'))
  assert.equal(q.zone, 'installed')
  assert.equal(ice.server, q.server)
})

test('Divert Power discounts a chosen rez; Drudge Work and Attitude Adjustment return selected agendas to R&D', () => {
  const g = fixture()
  start(g)
  g.corp.clicks = 4
  const ice = live(g, 'eli_1_0', 'hq'),
    t = install(g, 'enigma', 'rd'),
    n = g.corp.credits
  exercise(registry.divert_power.play!(g, add(g, 'divert_power')), d => pick(d, t, ice, /Done/))
  assert.equal(g.corp.credits, n)
  assert.ok(t.rezzed && !ice.rezzed)
  const drudge = live(g, 'drudge_work'),
    a = add(g, 'offworld_office')
  use(g, drudge, d => pick(d, a))
  assert.equal(drudge.counters.power, 2)
  assert.equal(a.zone, 'deck')
  const other = add(g, 'offworld_office', 'discard')
  exercise(registry.attitude_adjustment.play!(g, add(g, 'attitude_adjustment')), d => pick(d, other, /Done/))
  assert.equal(other.zone, 'deck')
})

test('NRDB 346 357 · Saraswati adds an advancement but locks scoring and rez. Isobel removes the token and Liberty uses exact points', () => {
  const g = fixture()
  start(g)
  const s = identity(g, 'saraswati_mnemonics_endless_exploration')
  const p = live(g, 'api_s_keeper_isobel'),
    a = add(g, 'offworld_office')
  use(g, s, d => pick(d, a, 'New remote'))
  assert.equal(a.counters.advancement, 1)
  assert.ok(a.marks.lockUntilCorpTurn)
  const n = g.corp.credits
  exercise(registry[p.id].on!.turnStart(g, p), d => pick(d, a))
  assert.equal(g.corp.credits, n + 3)
  assert.equal(a.counters.advancement, 0)
  const lib = live(g, 'lady_liberty'),
    t = add(g, 'offworld_office')
  g.corp.clicks = 3
  lib.counters.power = t.card.points!
  use(g, lib, d => pick(d, t))
  assert.equal(t.zone, 'scored')
})

test('Neurostasis moves chosen programs into stack; Hangeki grants an actual access or negative points', () => {
  let g = fixture()
  start(g)
  g.corp.credits = 20
  const trap = install(g, 'neurostasis', 'new'),
    x = install(g, 'corroder'), keep = install(g, 'datasucker')
  trap.counters.advancement = 1
  exercise(registry[trap.id].access!(g, trap), d => pick(d, x))
  assert.equal(x.zone, 'deck')
  assert.equal(keep.zone, 'installed')
  const q = live(g, 'pad_campaign'),
    op = add(g, 'hangeki')
  g.flags.lastTrash = 1
  step(g, 'credit')
  step(g, 'play', op)
  g.apply('corp', g.project('corp').actions.find(a => a.card === q.uid)!.key)
  g.apply('runner', g.project('runner').actions[0].key)
  g = reopen(g)
  g.apply('runner', g.project('runner').actions[0].key)
  assert.ok(g.corp.other.some(t => t.marks.removed && t.id === op.id))
})

test('Daruma swaps a root card with HQ and grants the Runner a jack-out', () => {
  const g = fixture()
  start(g)
  const p = live(g, 'daruma'),
    q = install(g, 'pad_campaign', p.server!),
    a = add(g, 'offworld_office')
  const r = run(g)
  r.server = p.server!
  r.phase = 'approach-server'
  exercise(registry[p.id].on!.approachServer(g, p), d => pick(d, q, a))
  assert.equal(q.zone, 'hand')
  assert.equal(a.server, r.server)
  assert.ok(r.ended)
})

test('SIU and Eavesdrop trace independently. Acme grants an extra tag on the outer ice only', () => {
  const g = fixture()
  start(g)
  identity(g, 'acme_consulting_the_truth_you_need')
  const ice = live(g, 'eli_1_0', 'rd'),
    siu = live(g, 'siu'),
    ears = add(g, 'eavesdrop')
  exercise(registry[siu.id].on!.turnStart(g, siu))
  assert.equal(g.runner.tags, 1)
  exercise(g.play(ears))
  assert.equal(ears.host, ice)
  const r = run(g)
  r.ice = ice
  assert.equal(g.mod('additionalTags'), 1)
  exercise(g.emit('encounter', ice))
  assert.equal(g.runner.tags, 2)
  r.phase = 'movement'
  assert.equal(g.mod('additionalTags'), 0)
})

test('The Outfit pays after bad publicity, Under the Bus trashes a connection and Embolus ends an attack', () => {
  const g = fixture()
  start(g)
  identity(g, 'the_outfit_family_owned_and_operated')
  const q = install(g, 'lewi_guilherme'),
    op = add(g, 'under_the_bus'),
    n = g.corp.credits
  exercise(registry[op.id].play!(g, op))
  assert.equal(q.zone, 'discard')
  assert.equal(g.corp.credits, n + 3)
  const p = live(g, 'embolus', 'rd')
  exercise(registry[p.id].on!.turnStart(g, p))
  assert.equal(p.counters.power, 1)
  const r = run(g)
  use(g, p)
  assert.ok(r.ended)
  assert.equal(p.counters.power, 0)
})

test('Building Blocks and Arella resume a free install after choosing its destination', () => {
  for (const id of ['building_blocks', 'arella_salvatore']) {
    let g = fixture()
    start(g)
    g.corp.credits = 40
    const ice = add(g, 'eli_1_0')
    if (id === 'building_blocks') {
      const op = add(g, id)
      step(g, 'credit')
      step(g, 'play', op)
    } else {
      const t = live(g, id),
        a = install(g, 'offworld_office', t.server)
      a.counters.advancement = 5
      step(g, 'credit')
      step(g, 'score', a)
    }
    for (let i = 0; i < 14 && !g.installed('corp').some(t => t.id === ice.id); i++) {
      const actions = g.project(g.actingSeat).actions
      g.apply(
        g.actingSeat,
        (actions.find(a => a.card === ice.uid) ?? actions.find(a => a.server === 'rd') ?? actions[0]).key,
      )
      g = reopen(g)
    }
    const installed = g.installed('corp').find(t => t.id === ice.id)!
    if (id === 'building_blocks') assert.ok(installed.rezzed)
    else assert.equal(installed.counters.advancement, 1)
  }
})

test('Hired Help charges a scored agenda before a run, while Giordano counts only the remaining agenda', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const p = live(g, 'hired_help', 'rd'),
    f = live(g, 'giordano_memorial_field', 'rd')
  assert.ok(registry[p.id].runRestriction!(g, p, 'rd'))
  for (let i = 0; i < 2; i++) g.addToScore(add(g, 'offworld_office'), 'runner')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  assert.ok(!g.run)
  g = reopen(g)
  g.apply('runner', g.project('runner').actions[0].key)
  assert.equal(g.runner.scored.length, 1)
  const n = g.runner.credits
  exercise(registry[f.id].on!.success(g, f))
  assert.equal(g.runner.credits, n - 2)
})

test('NRDB 1106 · Patchwork may trash Steelskin Scarring before Moshing requires three other cards', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  install(g, 'patchwork')
  while (g.runner.hand.length > 1) g.move(g.runner.hand.at(-1)!, 'deck')
  const m = add(g, 'moshing')
  assert.ok(!g.canPlay(m))
  const t = add(g, 'steelskin_scarring')
  assert.ok(g.canPlay(m))
  step(g, 'credit')
  const balance = g.runner.credits
  step(g, 'play', m)
  for (let i = 0; i < 9 && g.project('runner').phase !== 'action'; i++) {
    g = reopen(g)
    const actions = g.project('runner').actions
    g.apply('runner', (actions.find(a => a.card === t.uid) ?? actions[0]).key)
  }
  assert.equal(g.runner.credits, balance + 3)
  assert.equal(g.runner.hand.length, 3)
  assert.ok(g.runner.discard.some(p => p.id === m.id))
})

test('Too Big to Fail respects the pool threshold and Game Changer pays per stolen agenda', () => {
  const g = fixture(), bailout = add(g, 'too_big_to_fail')
  g.corp.credits = 10
  assert.equal(g.canPlay(bailout), false)
  g.corp.credits = 9
  exercise(g.play(bailout))
  assert.equal(g.corp.credits, 16)
  assert.equal(g.corp.badPub, 1)
  exercise(g.access(add(g, 'hostile_takeover')))
  exercise(g.access(add(g, 'priority_requisition')))
  const op = add(g, 'game_changer')
  const before = g.corp.clicks
  exercise(g.play(op))
  assert.equal(g.corp.clicks, before + 2)
  assert.equal(op.marks.removed, 1)
})
