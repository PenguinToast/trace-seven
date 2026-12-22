import test from 'node:test'
import assert from 'node:assert/strict'
import { basics } from '../../engine/actions.ts'
import { canRez, rezFee } from '../../engine/rez.ts'
import { registry } from '../../registry.ts'
import { type Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, live, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner(id = 'reina_roja_freedom_fighter') {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.corp.credits = 30
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, id)
  return g
}
const yes = (d: Decision) => d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d)
const server = (id: string) => (d: Decision) => d.options.some(o => o.mode === id) ? d.options.findIndex(o => o.mode === id) : pass(d)

test('NRDB 1122 1126 · Rook and Bishop obey lines of movement, stacking with Reina. Deep Red gives a free initial move', () => {
  const g = runner()
  const inside = install(g, 'ice_wall', 'rd'), outside = install(g, 'ice_wall', 'rd')
  const remote = install(g, 'ice_wall', 'new')
  install(g, 'deep_red')
  const rook = add(g, 'rook'), bishop = add(g, 'bishop')
  exercise(g.install(rook), d => pick(d, outside))
  assert.equal(rook.host, outside)
  assert.equal(rezFee(g, inside), 4)
  assert.equal(g.runner.clicks, 4)
  use(g, rook, d => {
    assert.ok(!d.options.some(o => o.card === remote.uid))
    return pick(d, inside)
  })
  exercise(g.install(bishop), d => pick(d, remote))
  use(g, bishop, d => pick(d, outside))
  activate(g, outside)
  assert.equal(g.strength(outside), -1)
  assert.equal(rezFee(g, inside), 3)
  assert.equal(g.memory(), 0)
  install(g, 'bishop')
  install(g, 'bishop')
  assert.equal(g.memory(), 1)
})

test('Pawn moves inward on a run anywhere, then promotes into a different piece for free', () => {
  const g = runner()
  const a = install(g, 'ice_wall', 'rd'), b = install(g, 'ice_wall', 'rd')
  const pawn = install(g, 'pawn'), next = add(g, 'rook', 'discard')
  use(g, pawn, d => pick(d, b))
  exercise(g.makeRun('hq'), pass)
  assert.equal(pawn.host, a)
  exercise(g.makeRun('hq'), d => d.options.some(o => o.card === next.uid) ? pick(d, next) : pass(d))
  assert.equal(pawn.zone, 'discard')
  assert.equal(next.zone, 'installed')
  assert.equal(g.runner.credits, 30)
})

function swapOntoCenter(id: string) {
  const g = runner('tao_salonga_telepresence_magician')
  const center = live(g, 'awakening_center', 'rd')
  const hosted = install(g, 'eli_1_0', 'host/' + center.uid)
  const ice = live(g, 'viktor_1_0', 'hq'), program = install(g, id)
  use(g, program, d => pick(d, ice))
  exercise(g.emit('score'), d => pick(d, hosted, ice))
  assert.equal(program.host, ice)
  assert.equal(ice.host, center)
  return { g, center, program }
}

test('Pawn promotes when Tāo moves its host onto Awakening Center and there is no inward position', () => {
  const { g, program } = swapOntoCenter('pawn')
  const next = add(g, 'knight', 'discard')
  exercise(g.makeRun('archives'), d => d.options.some(o => o.card === next.uid) ? pick(d, next) : pass(d))
  assert.equal(program.zone, 'discard')
  assert.equal(next.zone, 'installed')
})

test('Rook on hosted ice has no matching position but still taxes ice protecting the host server', () => {
  const { g, center, program } = swapOntoCenter('rook')
  const wall = install(g, 'ice_wall', 'rd'), other = install(g, 'eli_1_0', 'host/' + center.uid)
  assert.equal(registry.rook.abilities!(g, program, 'runner', 'action').length, 0)
  assert.equal(rezFee(g, wall), 3)
  assert.equal(rezFee(g, other), other.card.cost)
})

test('Bishop on hosted ice can move to either central or remote ice', () => {
  const { g, program } = swapOntoCenter('bishop')
  const central = install(g, 'ice_wall', 'rd'), remote = install(g, 'ice_wall', 'new')
  use(g, program, d => {
    assert.ok(d.options.some(o => o.card === central.uid))
    return pick(d, remote)
  })
  assert.equal(program.host, remote)
})

test('Gorman Drip counts basic Corp actions, never a mandatory draw or operation payout', () => {
  const g = runner()
  const drip = install(g, 'gorman_drip_v1')
  g.active = 'corp'
  g.corp.clicks = 3
  exercise(g.draw('corp', 1))
  exercise(g.play(add(g, 'hedge_fund')))
  for (const kind of ['credit', 'draw'])
    exercise(basics(g, 'corp', []).find(o => o.kind === kind)!.exec!())
  assert.equal(drip.counters.virus, 2)
  g.active = 'runner'
  use(g, drip)
  assert.equal(drip.zone, 'discard')
  assert.equal(g.runner.credits, 32)
})

test('Savoir-faire installs on Scheherazade once. LLDS expires and stealth sources respect breaker type', () => {
  const g = runner()
  install(g, 'cybersolutions_mem_chip')
  assert.equal(g.maxMemory(), 6)
  const savoir = install(g, 'savoir_faire')
  const host = install(g, 'scheherazade')
  install(g, 'llds_processor')
  for (const id of ['lockpick', 'dyson_fractal_generator', 'silencer']) install(g, id)
  const breaker = add(g, 'corroder')
  use(g, savoir, d => pick(d, breaker, host))
  assert.equal(breaker.host, host)
  assert.equal(g.runner.credits, 27)
  assert.equal(g.strength(breaker), 3)
  assert.equal(registry.savoir_faire.abilities!(g, savoir, 'runner', 'action').length, 0)
  g.serial++
  assert.equal(g.strength(breaker), 2)
  for (const t of [breaker, add(g, 'gordian_blade'), add(g, 'mimic')]) assert.equal(g.money('runner', 'stealth', t), 1)
})

test('Crusade Funding offsets Double costs. Voicepad pays an event and Power Nap counts earlier Doubles', () => {
  const g = runner()
  const voice = install(g, 'prepaid_voicepad')
  const crusade = install(g, 'starlight_crusade_funding')
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.clicks, 3)
  exercise(g.play(add(g, 'lucky_find')))
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.credits, 37)
  assert.equal(voice.counters.credit, 0)
  exercise(g.trash(crusade))
  exercise(g.play(add(g, 'power_nap')))
  assert.equal(g.runner.clicks, 2)
  assert.equal(g.runner.credits, 40)
})

test('Hostage installs a connection, Eureka discounts a console, and Capstone replaces only installed copies', () => {
  const g = runner()
  const john = add(g, 'john_masanori', 'deck')
  exercise(g.play(add(g, 'hostage')), d => pick(d, john))
  assert.equal(john.zone, 'installed')
  const console = add(g, 'blackguard', 'deck')
  const before = g.runner.credits
  const event = add(g, 'eureka')
  exercise(g.play(event), d => pick(d, console))
  assert.equal(console.zone, 'installed')
  assert.equal(g.runner.credits, before - event.card.cost! - 1)
  const capstone = install(g, 'capstone')
  const a = add(g, john.id), b = add(g, 'easy_mark')
  use(g, capstone, d => pick(d, a, b))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(b.zone, 'discard')
  const wall = install(g, 'ice_wall', 'rd')
  const extra = install(g, 'archer', 'rd')
  exercise(g.play(add(g, 'satellite_uplink')), d => pick(d, wall, extra, 'No'))
  assert.equal(wall.rezzed, true)
  assert.equal(extra.rezzed, false)
})

test('A second success and a second failure do not trigger John again. A recon run can jack out on first encounter', () => {
  const g = runner()
  install(g, 'john_masanori')
  const grifter = install(g, 'grifter')
  const wall = install(g, 'ice_wall', 'rd')
  activate(g, wall)
  const recon = add(g, 'recon')
  exercise(g.play(recon), d => d.focus === recon && d.options.some(o => o.answer) ? yes(d) : server('rd')(d))
  exercise(g.makeRun('rd'), pass)
  assert.equal(g.runner.tags, 1)
  for (let i = 0; i < 2; i++) exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.hand.length, 1)
  const before = g.runner.credits
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.credits, before + 1)
  delete g.flags.success
  exercise(g.emit('turnEnd'), pass)
  assert.equal(grifter.zone, 'discard')
})

test('False Echo offers rez or return. Copycat can redirect to a matching rezzed copy past the outer ice', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'hq')
  const echo = install(g, 'false_echo')
  exercise(g.makeRun('hq'), d => d.focus === echo ? yes(d) : pass(d))
  assert.ok(wall.rezzed)
  assert.equal(echo.zone, 'discard')
  const other = install(g, 'ice_wall', 'rd')
  activate(g, other)
  const cat = install(g, 'copycat')
  exercise(g.play(add(g, 'inside_job')), d => d.focus === cat ? yes(d) : server('hq')(d))
  assert.equal(g.flags['success:rd'], 1)
  assert.equal(cat.zone, 'discard')
})

test('Paintbrush expires after one run. Blackmail blocks ice rezzes and Running Interference increases their cost', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  const brush = install(g, 'paintbrush')
  use(g, brush, d => pick(d, wall, 'sentry'))
  assert.ok(g.subtype(wall, 'sentry'))
  const other = install(g, 'ice_wall', 'rd')
  const blackmail = add(g, 'blackmail')
  assert.equal(g.canPlay(blackmail), false)
  exercise(g.badPublicity(1))
  exercise(g.play(blackmail), d => {
    if (g.run) assert.equal(canRez(g, other), false)
    return server('rd')(d)
  })
  assert.ok(canRez(g, other))
  assert.equal(g.subtype(wall, 'sentry'), false)
  let checked = false
  exercise(g.play(add(g, 'running_interference')), d => {
    if (g.run) { checked = true; assert.equal(rezFee(g, other), 2) }
    return server('rd')(d)
  })
  assert.ok(checked)
})

test('Singularity trashes the root even when Queen’s Gambit bars normal access to the advanced card', () => {
  const g = runner()
  const target = install(g, 'hostile_takeover', 'new')
  exercise(g.play(add(g, 'queens_gambit')), d => d.options.length - 1)
  assert.equal(target.counters.advancement, 3)
  exercise(g.makeRun(target.server!), pass)
  assert.equal(target.zone, 'installed')
  const spare = install(g, 'pad_campaign', 'new')
  exercise(g.play(add(g, 'singularity')), server(target.server!))
  assert.equal(spare.zone, 'installed')
  assert.equal(target.zone, 'discard')
})

test('Schedule, Keyhole and Record Reconstructor replace breaches. Quest and Hemorrhage still count these successes', () => {
  const g = runner()
  const hq = add(g, 'hedge_fund')
  const schedule = install(g, 'expert_schedule_analyzer')
  const keyhole = install(g, 'keyhole')
  const reconstruct = install(g, 'record_reconstructor')
  const virus = install(g, 'hemorrhage')
  const quest = add(g, 'quest_completed')
  assert.equal(g.canPlay(quest), false)
  exercise(g.play(add(g, 'executive_wiretaps')))
  use(g, schedule, yes)
  const top = g.corp.deck[0]
  use(g, keyhole, d => d.focus === keyhole ? pick(d, top) : pass(d))
  assert.equal(top.zone, 'discard')
  const target = add(g, 'hedge_fund', 'discard')
  target.faceup = true
  exercise(g.makeRun('archives'), d => d.focus === reconstruct ? pick(d, target) : pass(d))
  assert.equal(g.corp.deck[0], target)
  assert.equal(virus.counters.virus, 3)
  for (const id of ['hq', 'rd', 'archives']) assert.equal(g.flags['breach:' + id], undefined)
  use(g, virus, d => pick(d, hq))
  assert.equal(hq.zone, 'discard')
  const agenda = install(g, 'hostile_takeover', 'new')
  exercise(g.play(quest), d => pick(d, agenda))
  assert.ok(g.runner.scored.includes(agenda))
})

test('Frame Job gives bad publicity. Flint breaches HQ without accessing its root then exposes an installed card', () => {
  const g = runner()
  const agenda = add(g, 'hostile_takeover')
  exercise(g.access(agenda))
  const flint = install(g, 'raymond_flint')
  const root = install(g, 'ash_2x3zb9cy', 'hq')
  const score = add(g, 'hostile_takeover')
  exercise(g.play(add(g, 'frame_job')), d => {
    assert.notEqual(d.focus, root)
    return pick(d, agenda)
  })
  assert.equal(g.corp.badPub, 1)
  assert.deepEqual(g.runner.scored, [score])
  use(g, flint, d => pick(d, root))
  assert.equal(flint.zone, 'discard')
})

test('Red Dress, Motivation, Activist Support and Hard at Work use the correct turn. Fall Guy protects another resource', () => {
  const g = runner()
  install(g, 'motivation')
  install(g, 'woman_in_the_red_dress')
  install(g, 'activist_support')
  const work = install(g, 'hard_at_work')
  exercise(g.emit('turnStart'), yes)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.runner.credits, 32)
  assert.equal(g.runner.clicks, 3)
  g.active = 'corp'
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.tags, 1)
  const protector = install(g, 'fall_guy')
  exercise(g.trashMany([work], 'corp'), d => pick(d, work))
  assert.equal(protector.zone, 'discard')
  assert.equal(work.zone, 'installed')
  g.active = 'runner'
  use(g, install(g, 'fall_guy'))
  assert.equal(g.runner.credits, 34)
})

test('Leverage prevents damage, Tallie can report the operation, and Lawyer Up removes the resulting tags', () => {
  const g = runner()
  const tallie = install(g, 'tallie_perrault')
  const leverage = add(g, 'leverage')
  assert.equal(g.canPlay(leverage), false)
  exercise(g.makeRun('hq'), pass)
  exercise(g.play(leverage), d => pick(d, 'Prevent all damage'))
  g.runner.tags = 1
  g.active = 'corp'
  exercise(g.play(add(g, 'scorched_earth')), yes)
  assert.equal(g.winner, undefined)
  assert.equal(g.runner.tags, 2)
  assert.equal(g.corp.badPub, 1)
  g.active = 'runner'
  use(g, tallie)
  exercise(g.play(add(g, 'lawyer_up')), d => d.options.length - 1)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.hand.length, 4)
})
