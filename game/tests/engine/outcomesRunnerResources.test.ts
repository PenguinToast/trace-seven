import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, label, next, options, play, put, rez, use } from '../rulings/rigCases.ts'

test('The four Companions accrue credits on turns and steals, with distinct spending restrictions', () => {
  const g = fixture(), spirits = ['fencer_fueno', 'mystic_maemi', 'paladin_poemu', 'trickster_taka']
    .map((id) => put(g, id))
  play(g.emit('turnStart'))
  add(g, 'offworld_office')
  play(g.makeRun('hq'))
  for (const p of spirits) assert.equal(p.counters.credit, 2, p.id)
  g.runner.credits = 0
  const program = add(g, 'cleaver'), connection = add(g, 'the_artist'), event = add(g, 'sure_gamble')
  assert.equal(g.money('runner', 'play', event), 2)
  assert.equal(g.money('runner', 'install', program), 2)
  assert.equal(g.money('runner', 'install', connection), 0)
  assert.equal(g.money('runner', 'ability', program), 0)
})

test('Fueno can take upkeep from the pool; Poemu forces a trash at three hosted credits', () => {
  const g = fixture(), fencer = put(g, 'fencer_fueno'), paladin = put(g, 'paladin_poemu')
  const target = put(g, 'cleaver')
  fencer.counters.credit = paladin.counters.credit = 3
  play(g.emit('turnEnd'), (d) => d.prompt === 'Trash one installed card' ? label(d, /Cleaver/) : next(d))
  assert.equal(g.runner.credits, 29)
  assert.equal(fencer.counters.credit, 3)
  assert.equal(target.zone, 'discard')
  assert.equal(paladin.zone, 'installed')
})

test('Either Backstitching or Info Bounty alone identifies one central on the Runner turn only', () => {
  for (const id of ['backstitching', 'info_bounty']) {
    const g = fixture()
    put(g, id)
    put(g, 'palisade', 'new')
    const marks = () => g.servers.filter(s => g.flags['mark:' + s.id])
    g.active = 'corp'
    play(g.emit('turnStart'))
    assert.equal(marks().length, 0, id)
    g.active = 'runner'
    play(g.emit('turnStart'))
    assert.equal(marks().length, 1, id)
    assert.ok(['hq', 'rd', 'archives'].includes(marks()[0].id), id)
  }
})

test('Backstitching and Info Bounty share a single mark and bypassing its ice earns the bounty', () => {
  const g = fixture(), p = put(g, 'backstitching')
  put(g, 'info_bounty')
  play(g.emit('turnStart'))
  const marked = g.servers.filter((s) => g.flags['mark:' + s.id])
  assert.equal(marked.length, 1)
  rez(g, 'palisade', marked[0].id)
  play(g.makeRun(marked[0].id))
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 32)
})

test('Cacophony awards only one counter for a steal and a trash in either order', () => {
  for (const first of ['offworld_office', 'regolith_mining_license']) {
    const g = fixture(), p = put(g, 'cacophony')
    for (const card of [first, first === 'offworld_office' ? 'regolith_mining_license' : 'offworld_office']) {
      add(g, card)
      play(g.makeRun('hq'), (d) => d.phase === 'access' ? label(d, /^(Steal|Trash)/) : next(d))
      assert.equal(p.counters.power, 1)
    }
    assert.equal(g.runner.points, 2)
    assert.equal(g.corp.discard.length, 1)
  }
})

test('Dæg charges a powered Runner card when the Corp scores, but cannot start an empty one', () => {
  const g = fixture()
  put(g, 'daeg_first_net_cat')
  const empty = put(g, 'solidarity_badge'), powered = put(g, 'endurance')
  g.active = 'corp'
  const agenda = put(g, 'offworld_office', 'new')
  agenda.counters.advancement = 4
  play(g.score(agenda), (d) => {
    assert.ok(d.options.every((o) => o.card !== empty.uid))
    return next(d)
  })
  assert.equal(powered.counters.power, 4)
})

test('Debbie accumulates run-event credits but only pays on her own runs', () => {
  const g = fixture()
  g.corp.points = 4
  const debbie = put(g, 'debbie_downtown_moreira')
  assert.equal(debbie.counters.credit, 2)
  const asset = add(g, 'regolith_mining_license'), event = add(g, 'take_a_dive')
  g.runner.credits = event.card.cost!
  play(g.play(event), (d) => {
    if (d.phase === 'access') assert.equal(label(d, /^Trash/), -1)
    return next(d)
  })
  assert.equal(debbie.counters.credit, 3)
  use(g, debbie, 'action', (d) => d.phase === 'access' ? label(d, /^Trash/) : next(d))
  assert.equal(asset.zone, 'discard')
  assert.equal(debbie.counters.credit, 0)
  assert.equal(g.runner.credits, 0)
})

test('Dr. Nuka spends one click and one power per draw, including the final three cards', () => {
  const g = fixture(), p = put(g, 'dr_nuka_vrolyck')
  assert.equal(p.counters.power, 2)
  use(g, p)
  assert.equal(p.counters.power, 1)
  assert.equal(g.runner.hand.length, 3)
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.clicks, 2)
})

test('Daily Casts pays to exhaustion; empty Smartware stays installed and can reload', () => {
  const g = fixture(), casts = put(g, 'daily_casts'), distributor = put(g, 'smartware_distributor')
  use(g, distributor)
  for (const expected of [33, 36, 39, 41]) {
    g.serial++
    play(g.emit('turnStart'))
    assert.equal(g.runner.credits, expected)
  }
  assert.equal(casts.zone, 'discard')
  assert.equal(distributor.zone, 'installed')
  use(g, distributor)
  assert.equal(distributor.counters.credit, 3)
})

test('Open Market pays out one credit, then can exhaust itself installing a job', () => {
  const g = fixture(), p = put(g, 'open_market')
  g.runner.credits = 0
  play(g.emit('turnStart'))
  assert.equal(g.runner.credits, 1)
  assert.equal(g.canInstall(add(g, 'cleaver')), false)
  const job = add(g, 'red_team')
  play(g.install(job))
  assert.equal(job.zone, 'installed')
  assert.equal(g.runner.credits, 1)
  assert.equal(p.zone, 'discard')
})

test('Side Hustle counts failed runs and pays six credits and a card on the fifth run', () => {
  const g = fixture(), p = put(g, 'side_hustle')
  rez(g, 'palisade')
  for (let i = 0; i < 4; i++) play(g.makeRun('hq'))
  assert.equal(p.counters.credit, 5)
  assert.equal(g.runner.credits, 30)
  play(g.makeRun('hq'))
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 36)
  assert.equal(g.runner.hand.length, 1)
})

test('Telework takes three separate turns to pay out and trash itself', () => {
  const g = fixture(), p = put(g, 'telework_contract')
  for (let turn = 1; turn <= 3; turn++) {
    g.serial++
    use(g, p)
    if (turn < 3) assert.equal(options(g, p).length, 0)
    assert.equal(g.runner.credits, 30 + turn * 3)
  }
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.clicks, 1)
})

test('Rent Rioters requires all three clicks, trashes itself and pays nine', () => {
  const g = fixture(), p = put(g, 'rent_rioters')
  g.runner.clicks = 2
  assert.equal(options(g, p).length, 0)
  g.runner.clicks++
  use(g, p)
  assert.equal(g.runner.clicks, 0)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 39)
})

test('The Artist has independent once-per-turn limits for income and installation', () => {
  const g = fixture(), artist = put(g, 'the_artist'), program = add(g, 'cleaver')
  g.runner.credits = 0
  use(g, artist)
  assert.equal(g.runner.credits, 2)
  use(g, artist)
  assert.equal(g.runner.credits, 0)
  assert.equal(program.zone, 'installed')
  add(g, 'cleaver')
  g.runner.credits = 10
  assert.equal(options(g, artist).length, 0)
})

test('The Back can recover trash abilities but not a card merely referring to the trash symbol', () => {
  const g = fixture(), back = put(g, 'the_back')
  back.counters.power = 1
  const other = add(g, 'the_back', 'discard')
  const heap = ['fermenter', 'simulchip', 'boomerang'].map((id) => add(g, id, 'discard'))
  use(g, back, 'action', (d) => {
    assert.ok(d.options.every((o) => o.card !== other.uid))
    return next(d)
  })
  assert.equal(back.zone, 'other')
  assert.equal(heap.filter((t) => t.zone === 'deck').length, 2)
  assert.equal(other.zone, 'discard')
  const moves = g.project('corp').events!.filter(e => e.kind === 'shuffle' || e.kind === 'transfer')
  assert.equal(moves.length, 1)
  assert.ok(moves[0].kind === 'shuffle' && moves[0].from === 'discard' && moves[0].count === 2)
})

test('Arruaceiras Crew can tag to weaken a barrier and immediately sacrifice itself to trash it', () => {
  const g = fixture(), crew = put(g, 'arruaceiras_crew'), ice = rez(g, 'palisade')
  play(g.makeRun('hq'), (d) => {
    const i = d.options.findIndex((o) => o.card === crew.uid)
    return i >= 0 ? i : next(d)
  })
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 28)
  assert.equal(crew.zone, 'discard')
  assert.equal(ice.zone, 'discard')
  assert.equal(g.flags['success:hq'], 1)
})
