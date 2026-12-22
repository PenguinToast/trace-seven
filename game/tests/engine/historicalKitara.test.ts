import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import { EncounterRow, refreshSubs } from '../../engine/encounterSubs.ts'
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

test('Warden Fatuma grants a first row to rezzed bioroids. Gbahali and Kongamato can finish a mixed break for Hippo', () => {
  const g = fixture()
  start(g)
  const hippo = install(g, 'hippo'),
    last = install(g, 'gbahali'),
    first = install(g, 'kongamato')
  install(g, 'cyberdelia')
  const w = live(g, 'warden_fatuma'),
    ice = live(g, 'eli_1_0', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  assert.equal(r.subs.length, 3)
  assert.equal(r.subs[0].native, false)
  exercise(g.trash(w), pass)
  refreshSubs(g)
  assert.equal(r.subs.length, 2)
  const n = g.runner.credits
  exercise(registry[last.id].abilities!(g, last, 'runner', 'encounter-ice')[0].exec!(), pass)
  assert.deepEqual(
    r.subs.map(s => !!s.broken),
    [false, true],
  )
  exercise(registry[first.id].abilities!(g, first, 'runner', 'encounter-ice')[0].exec!())
  assert.equal(ice.zone, 'discard')
  assert.equal(hippo.marks.removed, 1)
  assert.equal(g.runner.credits, n + 1)
})

test('Takobi spends power to boost non-AI breakers; Logic Bomb bypass sacrifices every click', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'takobi'),
    b = install(g, 'gordian_blade'),
    bomb = install(g, 'logic_bomb')
  const r = run(g)
  r.ice = live(g, 'enigma', 'rd')
  p.counters.power = 2
  g.runner.clicks = 3
  exercise(registry[p.id].abilities!(g, p, 'runner', 'encounter-ice')[0].exec!(), d => pick(d, b))
  assert.equal(g.strength(b), b.card.strength! + 3)
  exercise(registry[bomb.id].abilities!(g, bomb, 'runner', 'encounter-ice')[0].exec!())
  assert.ok(r.flags.bypass)
  assert.equal(g.runner.clicks, 0)
})

test('Friday Chip transfers a virus, and Acacia and Reverse Infection count only tokens removed', () => {
  const g = fixture()
  start(g)
  const plague = install(g, 'plague'),
    consume = install(g, 'consume'),
    chip = install(g, 'friday_chip')
  const acacia = install(g, 'acacia'),
    knob = install(g, 'knobkierie')
  exercise(registry.contaminate.play!(g, add(g, 'contaminate')), d => pick(d, chip))
  exercise(registry.friday_chip.on!.turnStart(g, chip), d => pick(d, consume))
  exercise(registry.knobkierie.on!.success(g, knob), d => pick(d, consume))
  exercise(registry.plague.on!.success(g, plague))
  assert.equal(plague.counters.virus, 2)
  assert.equal(consume.counters.virus, 2)
  const n = g.runner.credits,
    deck = g.runner.deck.length
  exercise(g.play(add(g, 'reverse_infection')))
  assert.equal(g.runner.credits, n + 6)
  assert.equal(acacia.zone, 'discard')
  assert.equal(g.runner.deck.length, deck - 2)
})

test('Calibration Testing and Bio Vault spend themselves and advancement tokens to halt a run', () => {
  const g = fixture()
  start(g)
  const v = live(g, 'bio_vault'),
    q = live(g, 'calibration_testing', v.server!)
  v.counters.advancement = 1
  use(g, q)
  assert.equal(v.counters.advancement, 2)
  const r = run(g)
  use(g, v)
  assert.equal(v.zone, 'discard')
  assert.ok(r.ended)
})

test('NGO Front cashes out; Rashida and Urban Renewal trash themselves before their payouts', () => {
  const g = fixture()
  start(g)
  const f = live(g, 'ngo_front'),
    r = live(g, 'rashida_jaheem'),
    u = live(g, 'urban_renewal')
  f.counters.advancement = 2
  const n = g.corp.credits,
    deck = g.corp.deck.length
  use(g, f, pass, 1)
  exercise(registry[r.id].on!.turnStart(g, r))
  assert.equal(g.corp.credits, n + 11)
  assert.equal(g.corp.deck.length, deck - 3)
  const cards = g.runner.hand.length
  for (let i = 0; i < 3; i++) exercise(registry[u.id].on!.turnStart(g, u))
  assert.equal(g.runner.hand.length, cards - 4)
  assert.equal(u.zone, 'discard')
})

test('Zer0 pays damage first and Lewi upkeep changes Corp hand size only while active', () => {
  const g = fixture()
  start(g)
  const l = install(g, 'lewi_guilherme'),
    z = install(g, 'zer0'),
    t = live(g, 'personalized_portal')
  assert.equal(g.handSize('corp'), 4)
  exercise(registry[l.id].on!.turnStart(g, l), d => pick(d, /Trash/))
  assert.equal(g.handSize('corp'), 5)
  const cards = g.runner.hand.length,
    n = g.corp.credits
  g.runner.clicks = 4
  use(g, z)
  exercise(registry[t.id].on!.turnStart(g, t))
  assert.equal(g.runner.hand.length, cards + 2)
  assert.equal(g.corp.credits, n + Math.floor((cards + 2) / 2))
})

test('Runner chooses whether to keep the Corp target; retaliation operations leave play', () => {
  const g = fixture()
  start(g)
  g.corp.credits = 35
  const item = install(g, 'zamba'),
    b = install(g, 'gordian_blade'),
    q = install(g, 'corroder')
  const wake = add(g, 'wake_up_call')
  assert.ok(registry[wake.id].playRestriction!(g, wake))
  g.flags.lastTrash = 1
  exercise(g.play(wake), d => pick(d, item, /Trash/))
  assert.equal(wake.marks.removed, 1)
  assert.equal(item.zone, 'discard')
  exercise(g.play(add(g, 'threat_assessment')), d => pick(d, q, /Take/))
  assert.equal(g.runner.tags, 2)
  exercise(g.play(add(g, 'self_growth_program')))
  assert.equal(q.zone, 'hand')
  assert.equal(b.zone, 'hand')
  exercise(g.play(add(g, 'riot_suppression')), d => pick(d, /Lose/))
  assert.equal(g.flags.nextClicks, -3)
})

test('Intake traces anywhere except Archives, and Standard Procedure counts matching revealed cards', () => {
  const g = fixture()
  start(g)
  g.corp.credits = 30
  const b = install(g, 'corroder'),
    p = add(g, 'intake')
  exercise(registry[p.id].access!(g, p), d => pick(d, b))
  assert.equal(b.zone, 'hand')
  g.move(p, 'discard')
  assert.ok(!registry[p.id].when!.access(g, p))
  const n = g.corp.credits
  exercise(registry.standard_procedure.play!(g, add(g, 'standard_procedure')), d => pick(d, 'Program'))
  assert.equal(g.corp.credits, n + 2 * g.runner.hand.filter(t => t.card.type === 'program').length)
})

test('Genotyping can recycle freshly trashed cards; Distract the Masses resumes choosing from HQ', () => {
  let g = fixture()
  start(g)
  g.corp.credits = 40
  const top = g.corp.deck[0]
  exercise(g.play(add(g, 'genotyping')), d => pick(d, top, /Done/))
  assert.equal(top.zone, 'deck')
  const m = add(g, 'distract_the_masses'),
    x = add(g, 'hedge_fund')
  step(g, 'credit')
  step(g, 'play', m)
  g = reopen(g)
  for (let i = 0; i < 9 && !g.corp.other.some(t => t.id === m.id && t.marks.removed); i++) {
    const d = g.project('corp')
    g.apply(
      'corp',
      (d.actions.find(a => a.card === x.uid) ?? d.actions.find(a => a.label.includes('Done')) ?? d.actions[0]).key,
    )
  }
  assert.ok(g.corp.other.some(t => t.id === m.id && t.marks.removed))
})

test('Restore the Acacia payout during Reverse Infection without losing the purge count', () => {
  let g = fixture()
  start(g)
  const p = install(g, 'acacia'),
    q = install(g, 'consume')
  q.counters.virus = 7
  const card = add(g, 'reverse_infection'),
    size = g.runner.deck.length
  step(g, 'credit')
  step(g, 'play', card)
  g.apply('corp', g.project('corp').actions.find(a => a.label.includes('Purge'))!.key)
  assert.equal(g.actingSeat, 'runner')
  g = reopen(g)
  g.apply('runner', g.project('runner').actions[0].key)
  assert.equal(g.runner.deck.length, size - 2)
  assert.ok(g.runner.discard.some(t => t.id === p.id))
})

test('419 and Asa Group both see the first installation. Jinja can install drawn ice protecting its server', () => {
  const g = fixture()
  start(g)
  const asa = identity(g, 'asa_group_security_through_vigilance'),
    t = add(g, 'eli_1_0'),
    q = add(g, 'pad_campaign')
  identity(g, '419_amoral_scammer')
  g.corp.credits = 20
  exercise(g.install(q, 'new'), d => pick(d, t, /Yes/))
  assert.equal(t.server, q.server)
  assert.equal(g.corp.credits, 19)
  const grid = live(g, 'jinja_city_grid', 'rd'),
    ice = add(g, 'enigma', 'deck')
  exercise(g.draw('corp', 1))
  assert.equal(ice.server, grid.server)
  assert.ok(!registry[asa.id].when!.install(g, asa, q))
})

test('Reconstruction Contract moves counters earned from meat damage. SSO counts public installed agenda points', () => {
  const g = fixture()
  start(g)
  const p = live(g, 'reconstruction_contract'),
    agenda = install(g, 'offworld_office', 'new'),
    ice = live(g, 'eli_1_0', 'rd')
  exercise(g.damage(1, 'meat', p))
  assert.equal(p.counters.advancement, 1)
  use(g, p, d => pick(d, agenda, '1'))
  assert.equal(agenda.counters.advancement, 1)
  agenda.faceup = true
  const id = identity(g, 'sso_industries_fueling_innovation')
  exercise(registry[id.id].on!.turnEnd(g, id), d => pick(d, ice))
  assert.equal(ice.counters.advancement, agenda.card.points)
})

test('Credit Kiting resumes a discounted install then gives a tag; Reclaim can retrieve the card it trashed', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const kite = add(g, 'credit_kiting'),
    p = add(g, 'gordian_blade')
  g.flags['success:rd'] = 1
  step(g, 'credit')
  step(g, 'play', kite)
  g = reopen(g)
  g.apply('runner', g.project('runner').actions.find(t => t.card === p.uid)!.key)
  assert.equal(g.runner.tags, 1)
  const q = install(g, 'reclaim'),
    b = add(g, 'corroder')
  g.runner.clicks = 4
  g.runner.credits = 20
  use(g, q, d => pick(d, b))
  assert.equal(b.zone, 'installed')
  assert.equal(q.zone, 'discard')
})

test('Crypt searches only virus programs, Emergent Creativity uses total printed installation costs', () => {
  const g = fixture()
  start(g)
  g.runner.clicks = 4
  g.runner.credits = 30
  const q = install(g, 'crypt'),
    x = add(g, 'consume', 'deck')
  q.counters.virus = 3
  use(g, q, d => pick(d, x))
  assert.equal(x.zone, 'installed')
  const p = add(g, 'gordian_blade'),
    t = add(g, 'corroder', 'deck'),
    n = g.runner.credits
  exercise(registry.emergent_creativity.play!(g, add(g, 'emergent_creativity')), d => pick(d, t, p, /Done/))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, n)
})

test('By Any Means trashes an accessed agenda and inflicts meat damage instead of stealing', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'by_any_means'),
    q = add(g, 'offworld_office', 'deck')
  exercise(g.play(p))
  run(g)
  const n = g.runner.hand.length
  exercise(g.access(q))
  assert.equal(q.zone, 'discard')
  assert.equal(g.runner.hand.length, n - 1)
})

test('No One Home prevents a batch of tags on a tied trace; failed White Hat allows shuffling from revealed HQ', () => {
  const g = fixture()
  start(g)
  g.runner.credits = 30
  const p = install(g, 'no_one_home')
  exercise(g.tag(3))
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  const t = add(g, 'offworld_office')
  exercise(registry.white_hat.play!(g, add(g, 'white_hat')), d =>
    d.traceBid && d.side === 'runner' ? 3 : pick(d, t, /Done/),
  )
  assert.equal(t.zone, 'deck')
})

test('Kuwinda charges after failure and trashes itself after core damage. Tempus lets the Runner lose two clicks instead', () => {
  const g = fixture()
  start(g)
  const p = live(g, 'kuwinda_k4h1u3')
  exercise(registry[p.id].on!.turnStart(g, p))
  assert.equal(p.counters.power, 1)
  exercise(registry[p.id].on!.turnStart(g, p))
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.core, 1)
  g.runner.clicks = 4
  exercise(registry.tempus.access!(g, add(g, 'tempus')))
  assert.equal(g.runner.clicks, 2)
})

test('Amani uses the scored advancement requirement. Trojan Horse limits trash to the winning trace margin', () => {
  const g = fixture()
  start(g)
  const p = live(g, 'amani_senai'),
    q = install(g, 'corroder'),
    a = add(g, 'offworld_office')
  exercise(registry[p.id].on!.score(g, p, a))
  assert.equal(q.zone, 'hand')
  const b = install(g, 'gordian_blade')
  exercise(registry.trojan_horse.play!(g, add(g, 'trojan_horse')), d => pick(d, b))
  assert.equal(b.zone, 'discard')
})

test('Azmari pays once for the named type. A successful forgery pays for the exposed asset', () => {
  const g = fixture()
  start(g)
  const id = identity(g, 'azmari_edtech_shaping_the_future'),
    n = g.corp.credits
  exercise(registry[id.id].on!.turnEnd(g, id), d => pick(d, 'Program'))
  install(g, 'corroder')
  install(g, 'gordian_blade')
  assert.equal(g.corp.credits, n + 2)
  const q = install(g, 'pad_campaign', 'new'),
    m = g.runner.credits
  exercise(registry.falsified_credentials.play!(g, add(g, 'falsified_credentials')), d => pick(d, 'Asset', q))
  assert.equal(g.runner.credits, m + 5)
})

test('HQ and Archives replacements skip normal access, including Glut Cipher with fewer than five cards', () => {
  const g = fixture()
  start(g)
  for (const t of g.corp.hand.slice()) g.move(t, 'discard')
  const t = add(g, 'pad_campaign'),
    q = add(g, 'offworld_office')
  const resolve = (id: string, server: string, choice: string) => {
    const p = add(g, id),
      r = run(g)
    r.server = server
    r.source = p
    exercise(registry[id].on!.replaceBreach(g, p), d => pick(d, choice))
    assert.ok(r.flags.noBreach)
  }
  const n = g.runner.credits
  resolve('embezzle', 'hq', 'Asset')
  assert.equal(t.zone, 'discard')
  assert.equal(q.zone, 'hand')
  assert.equal(g.runner.credits, n + 4)
  resolve('diversion_of_funds', 'hq', '3')
  assert.equal(g.runner.credits, n + 7)
  resolve('glut_cipher', 'archives', '')
  assert.equal(g.corp.hand.length, 1)
  for (const t of g.corp.discard.slice()) g.move(t, 'deck')
  resolve('glut_cipher', 'archives', '')
  assert.equal(g.corp.hand.length, 1)
})

test('Counterfeit credentials cannot earn credits for prevented exposure. Wari returns a matching exposed ice to HQ', () => {
  const g = fixture()
  start(g)
  const w = install(g, 'wari'),
    t = install(g, 'eli_1_0', 'hq'),
    q = install(g, 'pad_campaign', 'new')
  q.marks.preventExpose = 1
  const n = g.runner.credits
  exercise(registry.falsified_credentials.play!(g, add(g, 'falsified_credentials')), d => pick(d, 'Asset', q))
  assert.equal(g.runner.credits, n)
  exercise(registry[w.id].on!.success(g, w), d => pick(d, 'Barrier', t))
  assert.equal(w.zone, 'discard')
  assert.equal(t.zone, 'hand')
})

test('RNG Key reveals only the first access. Mwanza pays after a completed R&D breach', () => {
  const g = fixture()
  start(g)
  const k = install(g, 'rng_key'),
    grid = live(g, 'mwanza_city_grid', 'rd')
  const r = run(g)
  for (let i = 0; i < 5; i++) add(g, 'hedge_fund', 'deck')
  const n = g.runner.credits,
    m = g.corp.credits
  exercise(registry[k.id].on!.success(g, k), d => pick(d, '5'))
  exercise(g.breach('rd'), d => pick(d, /R&D/, /Gain 3/, /Leave/))
  assert.equal(r.accessed, 5)
  assert.equal(g.corp.credits, m + 10)
  assert.equal(g.runner.credits, n + 3)
  assert.equal(grid.zone, 'installed')
})

test('Wu and Compile return only the copies still installed at expiry', () => {
  const g = fixture()
  start(g)
  g.runner.credits = 40
  g.runner.clicks = 4
  const p = identity(g, 'kabonesa_wu_netspace_thrillseeker'),
    b = add(g, 'corroder', 'deck')
  use(g, p, d => pick(d, b))
  assert.equal(b.zone, 'installed')
  exercise(registry[p.id].on!.turnEnd(g, p))
  assert.ok(b.marks.removed)
  const q = add(g, 'compile'),
    x = add(g, 'gordian_blade', 'discard')
  run(g).source = q
  exercise(registry[q.id].on!.encounter(g, q), d => pick(d, 'Heap', x))
  assert.equal(x.zone, 'installed')
  exercise(registry[q.id].on!.runEnd(g, q))
  assert.equal(g.runner.deck.at(-1), x)
})

test('Assimilator turns events faceup then trashes them. Malia blanks its chosen resource until leaving play', () => {
  const g = fixture()
  start(g)
  g.runner.clicks = 4
  const a = install(g, 'assimilator'),
    e = add(g, 'sure_gamble')
  exercise(g.installFacedown([e], a))
  use(g, a, d => pick(d, e))
  assert.equal(e.zone, 'discard')
  const lewi = install(g, 'lewi_guilherme')
  const m = install(g, 'malia_z0l0k4', 'new')
  exercise(g.rez(m, Infinity), d => pick(d, lewi))
  assert.equal(g.handSize('corp'), 5)
  exercise(g.trash(m))
  assert.equal(g.handSize('corp'), 4)
})

test('Code Replicator repeats the rezzed ice and Slipstream can shift to a central at the same index', () => {
  const g = fixture()
  start(g)
  const ice = live(g, 'eli_1_0', 'rd'),
    target = live(g, 'enigma', 'hq'),
    q = live(g, 'code_replicator', 'rd')
  const p = install(g, 'slipstream'),
    r = run(g)
  r.ice = ice
  exercise(registry[q.id].on!.passIce(g, q, ice), d => (d.side === 'runner' ? pass(d) : 0))
  assert.equal(q.zone, 'discard')
  assert.equal(r.position, 1)
  assert.ok(!r.ended)
  exercise(registry[p.id].on!.passIce(g, p, ice), d =>
    d.options.some(o => o.card === target.uid) ? pick(d, target) : pass(d),
  )
  assert.equal(r.server, 'hq')
  assert.equal(r.position, 1)
})

test('Mti installs innermost and allows a jack out after earlier ice was approached', () => {
  const g = fixture()
  start(g)
  const outer = live(g, 'eli_1_0', 'rd'),
    p = identity(g, 'mti_mwekundu_life_improved'),
    t = add(g, 'enigma')
  const r = run(g)
  r.position = 0
  r.phase = 'approach-server'
  r.flags.approached = 1
  exercise(registry[p.id].on!.approachServer(g, p), d => (d.side === 'runner' ? 0 : pick(d, t, 'Decline')))
  assert.deepEqual(g.servers.find(s => s.id === 'rd')!.ice, [t, outer])
  assert.ok(r.ended)
})

test('Rogue Trading empties after three payouts and PAD Tap can be removed by the Corp', () => {
  const g = fixture()
  start(g)
  g.runner.clicks = 6
  g.corp.credits = 15
  const p = install(g, 'rogue_trading'),
    tap = install(g, 'pad_tap')
  const n = g.runner.credits
  for (let i = 0; i < 3; i++) use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.tags, 3)
  assert.equal(g.runner.credits, n + 18)
  const ability = registry[tap.id].abilities!(g, tap, 'corp', 'action')[0]
  exercise(ability.exec!())
  assert.equal(tap.zone, 'discard')
  assert.equal(g.corp.credits, 12)
})

test('Freedom can split virus payments and Trypano trashes its host at five counters', () => {
  const g = fixture()
  start(g)
  const p = identity(g, 'freedom_khumalo_crypto_anarchist'),
    a = install(g, 'consume'),
    b = install(g, 'friday_chip')
  const t = add(g, 'hedge_fund')
  a.counters.virus = 2
  b.counters.virus = 3
  exercise(registry[p.id].accessAbilities!(g, p, t)[0].exec!())
  assert.equal(a.counters.virus + b.counters.virus, 0)
  assert.equal(t.zone, 'discard')
  const ice = live(g, 'eli_1_0', 'rd'),
    x = install(g, 'trypano')
  x.counters.virus = 4
  exercise(registry[x.id].on!.turnStart(g, x))
  assert.equal(ice.zone, 'discard')
})

test('Overseer offers a tag for a trashed card in its root. Kasi String and Jackpot can pay from the same scored card', () => {
  const g = fixture()
  start(g)
  g.corp.credits = 20
  const m = live(g, 'overseer_matrix'),
    q = live(g, 'pad_campaign', m.server)
  run(g).server = m.server!
  exercise(g.trashMany([q], 'runner'))
  assert.equal(g.runner.tags, 1)
  const k = install(g, 'kasi_string'),
    j = install(g, 'jackpot')
  exercise(registry[j.id].on!.turnStart(g, j))
  k.counters.power = 3
  exercise(registry[k.id].on!.runEnd(g, k))
  const n = g.runner.credits
  exercise(g.payments.settle(g), d => pick(d, '1'))
  assert.equal(k.zone, 'scored')
  assert.equal(j.zone, 'discard')
  assert.equal(g.runner.credits, n + 1)
})

test('Because I Can replaces remote access and shuffles the root, and Marathon returns to the grip on success', () => {
  const g = fixture()
  start(g)
  const q = live(g, 'pad_campaign'),
    p = add(g, 'because_i_can'),
    m = add(g, 'marathon')
  const r = run(g)
  r.server = q.server!
  r.successful = true
  r.source = p
  exercise(registry[p.id].on!.replaceBreach(g, p))
  assert.ok(r.flags.noBreach)
  assert.equal(q.zone, 'deck')
  g.move(m, 'other')
  exercise(registry[m.id].on!.runEnd(g, m))
  assert.equal(m.zone, 'hand')
  assert.ok(g.flags['noRun:' + r.server])
})

test('Gebrselassie extends a pump beyond the run; Flame-out funds only its hosted program and trashes it at end of turn', () => {
  const g = fixture()
  start(g)
  g.runner.clicks = 4
  const f = install(g, 'flame_out'),
    b = install(g, 'corroder'),
    p = install(g, 'gebrselassie')
  g.rehost(f, b)
  use(g, p, d => pick(d, b))
  run(g)
  g.boost(b, 3)
  run(g)
  assert.equal(g.strength(b), b.card.strength! + 3)
  g.runner.credits = 0
  exercise(g.fund('runner', 1, { purpose: 'ability', target: b }))
  assert.equal(f.counters.credit, 8)
  exercise(g.emit('turnEnd'), pass)
  assert.equal(b.zone, 'discard')
})

test('Mti restores during the innermost installation after the Runner passes unrezzed outer ice', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  identity(g, 'mti_mwekundu_life_improved')
  const old = install(g, 'eli_1_0', 'rd'),
    next = add(g, 'enigma')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(t => t.kind === 'run' && t.server === 'rd')!.key)
  for (let i = 0; i < 14 && !g.project('corp').actions.some(a => a.card === next.uid); i++) step(g, 'continue')
  g.apply('corp', g.project('corp').actions.find(a => a.card === next.uid)!.key)
  g = reopen(g)
  g.apply('corp', g.project('corp').actions.find(a => a.label === 'Decline')!.key)
  g.apply('runner', g.project('runner').actions[0].key)
  assert.ok(!g.run)
  assert.deepEqual(
    g.servers.find(s => s.id === 'rd')!.ice.map(t => t.id),
    [next.id, old.id],
  )
})

test('Run events choose among distinct legal servers and Marathon bars a repeat this turn', () => {
  for (const id of ['marathon', 'because_i_can', 'compile']) {
    const g = fixture()
    g.active = 'runner'
    start(g)
    const site = install(g, 'pad_campaign', 'new').server!
    install(g, 'pad_campaign', 'new')
    const p = add(g, id)
    exercise(g.play(p), d =>
      d.options.some(o => o.server === site) ? d.options.findIndex(o => o.server === site) : pass(d),
    )
    assert.ok(!g.run)
    if (id === 'marathon') {
      assert.equal(p.zone, 'hand')
      assert.ok(g.flags['noRun:' + site])
    } else assert.equal(p.zone, 'discard')
  }
})

test('NRDB 308 · Moving Gebrselassie to another host expires only the strength for which it extended the duration', () => {
  const g = fixture()
  start(g)
  g.runner.clicks = 4
  const p = install(g, 'gebrselassie'),
    a = install(g, 'corroder'),
    b = install(g, 'mimic')
  use(g, p, d => pick(d, a))
  a.marks.turnStrength = 2
  a.marks.strengthTurn = g.serial
  const base = g.strength(a)
  run(g)
  g.boost(a, 3)
  g.run = undefined
  assert.equal(g.strength(a), base + 3)
  use(g, p, d => pick(d, b))
  assert.equal(g.strength(a), base)
  use(g, p, d => pick(d, a))
  assert.equal(g.strength(a), base)
})

test('NRDB 322 · Mandatory net damage prevention prevents the payment for Zer0 and Formicary', () => {
  const g = fixture()
  g.active = 'runner'
  start(g)
  const p = install(g, 'zer0'),
    guru = install(g, 'guru_davinder')
  const ice = live(g, 'formicary', 'rd'),
    hand = g.runner.hand.length
  assert.equal(registry[p.id].abilities!(g, p, 'runner', 'action').length, 0)
  const r = run(g)
  r.ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]))
  assert.ok(r.ended)
  assert.equal(g.runner.hand.length, hand)
  assert.equal(guru.zone, 'installed')
})

test('NRDB 973 · Gebrselassie extends both Berserker’s encounter bonus and Takobi’s separate bonus on that host', () => {
  const g = fixture()
  start(g)
  g.runner.clicks = 3
  const p = install(g, 'gebrselassie'),
    blade = install(g, 'berserker'),
    t = install(g, 'takobi')
  use(g, p, d => pick(d, blade))
  const ice = live(g, 'eli_1_0', 'rd'),
    base = g.strength(blade)
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  exercise(g.emit('encounter', ice))
  t.counters.power = 2
  exercise(registry[t.id].abilities!(g, t, 'runner', 'encounter-ice')[0].exec!())
  g.run = undefined
  assert.equal(g.strength(blade), base + 5)
  g.serial++
  assert.equal(g.strength(blade), base)
})

test('Gene Splicer, False Flag and Echo Chamber move to the score area without triggering a score', () => {
  const g = fixture(); start(g)
  const a = live(g, 'gene_splicer'), b = live(g, 'false_flag'), c = live(g, 'echo_chamber')
  a.counters.advancement = 3; b.counters.advancement = 7
  const hand = g.runner.hand.length
  exercise(registry[a.id].access!(g, a)); exercise(registry[b.id].access!(g, b))
  assert.equal(g.runner.hand.length, hand - 3)
  assert.equal(g.runner.tags, 3)
  g.corp.clicks = 5
  for (const t of [a, b, c]) use(g, t)
  assert.equal(g.corp.scored.length, 3)
  assert.equal(g.corp.clicks, 0)
  assert.ok(!g.flags.score)
})

test('Economic Warfare has a threshold, while Market Forces pays only credits actually lost', () => {
  const g = fixture(); start(g)
  const econ = add(g, 'economic_warfare'), force = add(g, 'market_forces'), hit = add(g, 'high_profile_target')
  assert.ok(registry[econ.id].playRestriction!(g, econ))
  g.flags.lastSuccess = 1
  g.runner.credits = 7
  exercise(registry[econ.id].play!(g, econ))
  exercise(registry[econ.id].play!(g, econ))
  assert.equal(g.runner.credits, 3)
  g.runner.tags = 2
  const n = g.corp.credits, hand = g.runner.hand.length
  exercise(registry[force.id].play!(g, force))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, n + 3)
  exercise(registry[hit.id].play!(g, hit))
  assert.equal(g.runner.hand.length, hand - 4)
})

test('NRDB 297 · Nyashia spends a counter to extend a breach and Upya spends three successes for two clicks', () => {
  const g = fixture(); g.active = 'runner'; start(g)
  const up = install(g, 'upya'), ny = install(g, 'nyashia')
  for (let i = 0; i < 3; i++) { run(g); exercise(g.emit('success')) }
  const r = g.run!
  r.flags['breaching:rd'] = 1
  exercise(g.emit('breach'), () => 1)
  assert.equal(r.extra, 1)
  assert.equal(ny.counters.power, 2)
  assert.equal(up.counters.power, 3)
  g.run = undefined
  const n = g.runner.clicks
  use(g, up)
  assert.equal(g.runner.clicks, n + 1)
  assert.equal(up.counters.power, 0)
})

test('NRDB 294 · Corporate Grant applies to the first install. Replacing it with Death and Taxes pays on later installs and trashes', () => {
  const g = fixture(); start(g)
  g.corp.credits = g.runner.credits = 15
  const grant = add(g, 'corporate_grant')
  exercise(g.play(grant))
  const first = g.corp.credits
  install(g, 'mimic'); install(g, 'daily_casts')
  assert.equal(g.corp.credits, first - 1)
  exercise(g.play(add(g, 'death_and_taxes')))
  assert.equal(grant.zone, 'discard')
  live(g, 'technoco')
  const t = add(g, 'corroder'), before = g.corp.credits, runner = g.runner.credits
  exercise(g.install(t))
  assert.equal(g.runner.credits, runner - t.card.cost! - 1)
  assert.equal(g.corp.credits, before + 2)
  exercise(g.trashMany([t], 'runner'))
  assert.equal(g.corp.credits, before + 3)
})

test('Black Hat gives persistent multiaccess on an evaded trace. An agenda accessed under Kill Switch triggers core damage', () => {
  const g = fixture(); start(g)
  const hat = add(g, 'black_hat'), k = add(g, 'kill_switch')
  exercise(registry[hat.id].play!(g, hat), d => d.side === 'runner' ? 4 : 0)
  const agendas = Array.from({ length: 3 }, () => add(g, 'hostile_takeover', 'deck'))
  exercise(g.makeRun('rd'), pass)
  assert.ok(agendas.every(t => g.runner.scored.includes(t)))
  exercise(g.play(k))
  const a = add(g, 'offworld_office', 'deck')
  exercise(g.access(a))
  assert.equal(g.runner.core, 1)
  assert.ok(g.runner.scored.includes(a))
  assert.equal(k.zone, 'discard')
})
