import test from 'node:test'
import assert from 'node:assert/strict'
import { add, dynamic, fixture, next, play, put, rez, use } from '../rulings/rigCases.ts'
import { pick } from '../rulings/corpRulingsHelpers.ts'

test('Sure Gamble, Creative Commission and VRcation pay their printed costs even on the last click', () => {
  for (const [id, credits, cards, penalty] of [
    ['sure_gamble', 34, 0, 0], ['creative_commission', 34, 0, 1], ['vrcation', 29, 4, 1],
  ] as const) {
    for (const remaining of [0, 2]) {
      const g = fixture()
      g.runner.clicks = remaining
      play(g.play(add(g, id)))
      assert.equal(g.runner.credits, credits, id)
      assert.equal(g.runner.hand.length, cards, id)
      assert.equal(g.runner.clicks, Math.max(0, remaining - penalty), id)
    }
  }
})

test('Running Hot trades core damage for three usable clicks', () => {
  const g = fixture()
  add(g, 'sure_gamble')
  g.runner.clicks = 0
  play(g.play(add(g, 'running_hot')))
  assert.equal(g.runner.core, 1)
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.hand.length, 0)
  assert.ok(!g.winner)
})

test('Implants and Marrow damage the grip on install and distinguish core from meat damage', () => {
  for (const [id, core] of [
    ['wake_implant_v2a_jrj', 0], ['pan_weave', 0], ['hippocampic_mechanocytes', 0],
    ['marrow', 1], ['basilar_synthgland_2kvj', 2],
  ] as const) {
    const g = fixture()
    add(g, 'sure_gamble')
    add(g, 'cleaver')
    const card = put(g, id)
    assert.equal(g.runner.hand.length, 2 - (core || 1), id)
    assert.equal(g.runner.core, core, id)
    if (id === 'hippocampic_mechanocytes') assert.equal(card.counters.power, 2)
  }
})

test('Az and Masterwork each reward only the first hardware install this turn', () => {
  const g = fixture(undefined, 'az_mccaffrey_mechanical_prodigy')
  for (const id of ['masterwork_v37', 'docklands_pass']) {
    const p = add(g, id), before = g.runner.credits
    play(g.install(p))
    assert.equal(g.runner.credits, before - p.card.cost! + Number(id === 'masterwork_v37'))
    assert.equal(g.runner.hand.length, 1)
  }
})

test('GAMEDRAGON can transfer to a different breaker as the turn begins', () => {
  const g = fixture(), a = put(g, 'cleaver'), b = put(g, 'carmen')
  const hardware = put(g, 'gamedragon_pro', undefined, d => pick(d, a))
  assert.equal(hardware.host, a)
  play(g.emit('turnStart'), d => pick(d, b))
  assert.equal(hardware.host, b)
})

test('Sable, Virtuoso and Tunnel Vision each identify a central mark without any other mark card', () => {
  const sable = 'nyusha_sable_sintashta_symphonic_prodigy'
  for (const id of [sable, 'virtuoso', 'tunnel_vision']) {
    const g = fixture(undefined, id === sable ? id : undefined)
    if (id !== sable) put(g, id)
    play(g.emit('turnStart'))
    assert.equal(['hq', 'rd', 'archives'].filter(s => g.flags['mark:' + s]).length, 1, id)
  }
})

test('Botulus gets a counter on installation and another on the Runner turn', () => {
  const g = fixture(), host = rez(g, 'palisade'), card = put(g, 'botulus')
  assert.equal(card.host, host)
  assert.equal(card.counters.virus, 1)
  g.active = 'corp'
  play(g.emit('turnStart'))
  assert.equal(card.counters.virus, 1)
  g.active = 'runner'
  play(g.emit('turnStart'))
  assert.equal(card.counters.virus, 2)
})

test('Revolver starts loaded, and Lobisomem gains another charge by fully breaking a code gate', () => {
  const g = fixture()
  assert.equal(put(g, 'revolver').counters.power, 6)
  const wolf = put(g, 'lobisomem')
  assert.equal(wolf.counters.power, 1)
  rez(g, 'whitespace')
  play(g.makeRun('hq'), dynamic)
  assert.equal(wolf.counters.power, 2)
})

test('Leech gains a virus on a central success only', () => {
  const g = fixture(), leech = put(g, 'leech'), asset = put(g, 'nico_campaign', 'new')
  play(g.makeRun(asset.server!))
  assert.ok(!leech.counters.virus)
  play(g.makeRun('archives'))
  assert.equal(leech.counters.virus, 1)
})

test('Curupira spends three counters to bypass a barrier without paying to break it', () => {
  const g = fixture(), p = put(g, 'curupira')
  p.counters.power = 3
  rez(g, 'palisade')
  play(g.makeRun('hq'))
  assert.equal(p.counters.power, 0)
  assert.equal(g.runner.credits, 30)
  assert.ok(g.flags.success)
})

test('Always Have a Backup Plan bypasses the stopping ice on the retry', () => {
  const g = fixture()
  rez(g, 'palisade')
  const target = add(g, 'offworld_office')
  play(g.play(add(g, 'always_have_a_backup_plan')))
  assert.equal(g.flags.runs, 2)
  assert.ok(g.runner.scored.includes(target))
})

test('Hannah takes a tag only if her remote run fails', () => {
  for (const stopped of [true, false]) {
    const g = fixture(), card = put(g, 'hannah_wheels_pilintra')
    const site = put(g, 'offworld_office', 'new').server!
    if (stopped) rez(g, 'palisade', site)
    use(g, card)
    assert.equal(g.runner.tags, Number(stopped))
  }
})

test('Window of Opportunity derezzes a blocker and lets the Corp turn it back on for free', () => {
  const g = fixture(), ice = rez(g, 'palisade'), target = add(g, 'offworld_office')
  g.corp.credits = 0
  play(g.play(add(g, 'window_of_opportunity')))
  assert.ok(g.runner.scored.includes(target))
  assert.ok(ice.rezzed)
  assert.equal(g.corp.credits, 0)
  const log = g.project('corp').log
  const derez = log.indexOf('Palisade derezzed · Window of Opportunity')
  assert.ok(derez >= 0 && derez < log.lastIndexOf('Corp rezzes Palisade for 0 credits · Window of Opportunity'))
})

test('Clean Getaway earns its payout on success while Katorga Breakout recovers a card', () => {
  for (const stopped of [false, true]) {
    const g = fixture()
    if (stopped) rez(g, 'palisade')
    play(g.play(add(g, 'clean_getaway')))
    assert.equal(g.runner.credits, stopped ? 27 : 33)
    const target = add(g, 'cleaver', 'discard')
    play(g.play(add(g, 'katorga_breakout')))
    assert.equal(target.zone, stopped ? 'discard' : 'hand')
  }
})

test('Finality reaches the fourth card of R&D after paying core damage', () => {
  const g = fixture()
  add(g, 'cleaver')
  const target = add(g, 'greenmail', 'deck')
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund', 'deck')
  play(g.play(add(g, 'finality')))
  assert.equal(g.runner.core, 1)
  assert.ok(g.runner.scored.includes(target))
})

test('Devadatta Drone and Trick Shot stack to reach the third card of R&D', () => {
  const g = fixture(), drone = put(g, 'devadatta_drone')
  assert.equal(drone.counters.power, 2)
  const target = add(g, 'greenmail', 'deck')
  add(g, 'hedge_fund', 'deck')
  add(g, 'hedge_fund', 'deck')
  const shot = add(g, 'trick_shot')
  let held = 0
  play(g.play(shot), d => {
    held = Math.max(held, shot.counters.credit ?? 0)
    return d.focus === drone ? pick(d, 'Spend 1') : next(d)
  })
  assert.equal(held, 6)
  assert.equal(drone.counters.power, 1)
  assert.ok(g.runner.scored.includes(target))
})

test('Methuselah converts a spare piece of hardware into hosted credits at run start', () => {
  const g = fixture(), console = put(g, 'methuselah'), spare = add(g, 'docklands_pass')
  play(g.makeRun('hq'))
  assert.equal(spare.zone, 'discard')
  assert.equal(console.counters.credit, 2)
})

test('Prognostic Q-Loop privately shows the top two cards in order without drawing them', () => {
  const g = fixture()
  put(g, 'prognostic_q_loop')
  const a = add(g, 'carmen', 'deck'), b = add(g, 'cleaver', 'deck')
  play(g.makeRun('hq'))
  assert.deepEqual(g.runner.deck.slice(0, 2), [b, a])
  assert.ok(g.project('runner').log.some(s => s.includes('Cleaver, Carmen')))
  assert.ok(!g.project('corp').log.some(s => s.includes('Cleaver')))
  const look = g.project('runner').events?.find(e => e.kind === 'look')
  assert.equal(look?.deck, 'runner')
  assert.deepEqual(look.ids, [b.id, a.id])
  assert.ok(!g.project('corp').events?.some(e => e.kind === 'look' || e.kind === 'reveal'))
})

test('Trickster Taka charges a tag to keep three hosted credits or trashes itself', () => {
  for (const keep of [true, false]) {
    const g = fixture(), p = put(g, 'trickster_taka')
    p.counters.credit = 3
    play(g.emit('turnEnd'), d => pick(d, keep ? 'Yes' : 'No'))
    assert.equal(p.zone, keep ? 'installed' : 'discard')
    assert.equal(g.runner.tags, Number(keep))
  }
})

test('Spark of Inspiration installs the first program at a discount and returns skipped cards', () => {
  const g = fixture(), deeper = add(g, 'lobisomem', 'deck'), target = add(g, 'carmen', 'deck')
  const event = add(g, 'sure_gamble', 'deck')
  play(g.play(add(g, 'spark_of_inspiration')))
  assert.equal(target.zone, 'installed')
  assert.ok(g.runner.deck.includes(event))
  assert.ok(g.runner.deck.includes(deeper))
  const reveal = g.project('corp').events!.find(e => e.kind === 'reveal')!
  assert.deepEqual(reveal.ids, [event.id, target.id])
  assert.equal(reveal.from, 'deck')
  assert.equal(g.runner.credits, 27)
})

test('Mutual Favor fetches a breaker and can install it only after a successful run', () => {
  for (const ran of [false, true]) {
    const g = fixture(), target = add(g, 'cleaver', 'deck')
    if (ran) play(g.makeRun('hq'))
    play(g.play(add(g, 'mutual_favor')))
    assert.equal(target.zone, ran ? 'installed' : 'hand')
    assert.equal(g.runner.credits, ran ? 27 : 30)
  }
})
