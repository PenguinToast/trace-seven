import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d)

test('Successful runs can turn a matching shard in grip into its later, separate paid ability', () => {
  const g = runner()
  for (const [server, name] of [['rd', 'eden'], ['hq', 'utopia'], ['archives', 'hades']]) {
    const p = add(g, name + '_shard')
    exercise(g.makeRun(server), yes)
    assert.equal(p.zone, 'installed')
    assert.equal(g.runner.credits, 30)
    assert.equal(g.flags['breach:' + server], undefined)
    use(g, p)
    assert.equal(p.zone, 'discard')
    if (server === 'rd') assert.equal(g.corp.hand.length, 2)
    if (server === 'hq') assert.equal(g.corp.hand.length, 0)
    if (server === 'archives') assert.equal(g.flags['breach:archives'], 1)
  }
})

test('Cyber Threat runs without a rez window unless Corp chooses a legal ice up front', () => {
  for (const rez of [false, true]) {
    const g = runner()
    const wall = install(g, 'ice_wall', 'hq')
    exercise(g.play(add(g, 'cyber_threat')), d => {
      if (g.run) {
        assert.ok(!d.options.some(o => o.kind === 'rez'))
        return pass(d)
      }
      return rez ? pick(d, 'HQ', wall) : d.options.some(o => o.card === wall.uid) ? pass(d) : pick(d, 'HQ')
    })
    assert.equal(!!wall.rezzed, rez)
    assert.equal(!!g.flags.success, !rez)
  }
})

test('Social Engineering pays on rez, Nasir resets only on immediate encounter, and Consciousness draws', () => {
  const g = runner()
  identity(g, 'nasir_meidan_cyber_explorer')
  install(g, 'collective_consciousness')
  const target = install(g, 'ice_wall', 'rd')
  exercise(g.play(add(g, 'social_engineering')), d => pick(d, target))
  const before = g.runner.credits
  exercise(g.rez(target), pass)
  assert.equal(g.runner.credits, before + 1)
  const t = install(g, 'ice_wall', 'hq')
  exercise(g.makeRun('hq'), d => d.options.some(o => o.kind === 'rez') ? pick(d, t) : pass(d))
  assert.equal(t.rezzed, true)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.credits, 1)
  g.runner.credits = 7
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.credits, 7)
})

test('Lamprey and Ixodidae distinguish losing credits from spending them. Fester needs two on purge', () => {
  const g = runner()
  const lamprey = install(g, 'lamprey')
  const bug = install(g, 'ixodidae')
  install(g, 'fester')
  g.corp.credits = 2
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.corp.credits, 1)
  assert.equal(g.runner.credits, 31)
  exercise(g.emit('purge'), pass)
  assert.equal(g.corp.credits, 1)
  assert.equal(lamprey.zone, 'discard')
  assert.equal(bug.zone, 'discard')
  g.corp.credits = 4
  exercise(g.emit('purge'))
  assert.equal(g.corp.credits, 2)
})

test('Cache can spend Incubator counters after its additional trash cost. Order of Sol triggers once on bankruptcy', () => {
  const g = runner()
  const cache = install(g, 'cache')
  const src = install(g, 'incubator')
  exercise(g.emit('turnStart'), pass)
  use(g, src, d => pick(d, cache))
  assert.equal(cache.counters.virus, 4)
  assert.equal(src.zone, 'discard')
  use(g, cache)
  assert.equal(g.runner.credits, 31)
  install(g, 'order_of_sol')
  g.gain('runner', -31)
  assert.equal(g.runner.credits, 1)
  g.gain('runner', -1)
  assert.equal(g.runner.credits, 0)
})

test('LLDS can pay to save hardware repeatedly or trash itself. Trade-In costs bypass prevention', () => {
  const g = runner()
  const protector = install(g, 'llds_energy_regulator')
  const hw = install(g, 'box_e')
  assert.equal(g.handSize('runner'), 7)
  assert.equal(g.maxMemory(), 6)
  exercise(g.trashMany([hw], 'corp'), d => pick(d, hw, /Pay/))
  assert.equal(hw.zone, 'installed')
  assert.equal(g.runner.credits, 27)
  exercise(g.trashMany([hw], 'corp'), d => pick(d, hw, /Trash/))
  assert.equal(protector.zone, 'discard')
  assert.equal(hw.zone, 'installed')
  install(g, 'llds_energy_regulator')
  const astro = add(g, 'astrolabe', 'deck')
  const trade = add(g, 'trade_in')
  exercise(g.play(trade), d => pick(d, hw, astro))
  assert.equal(hw.zone, 'discard')
  assert.equal(astro.zone, 'hand')
  assert.equal(g.runner.credits, 27 - trade.card.cost! + Math.floor(hw.card.cost! / 2))
})

test('Supplier hosts dormant hardware. Installing Astrolabe enables one draw per new remote. Leela bounces an unrezzed card', () => {
  const g = runner()
  identity(g, 'leela_patel_trained_pragmatist')
  const host = install(g, 'the_supplier')
  const hw = add(g, 'astrolabe')
  use(g, host, d => pick(d, hw))
  assert.equal(g.maxMemory(), 4)
  exercise(g.emit('turnStart'), d => pick(d, hw))
  assert.equal(hw.zone, 'installed')
  assert.equal(g.maxMemory(), 5)
  assert.equal(g.runner.credits, 30)
  const agenda = install(g, 'hostile_takeover', 'new')
  const wall = install(g, 'ice_wall', agenda.server)
  assert.equal(g.runner.hand.length, 1)
  agenda.counters.advancement = g.advancement(agenda)
  exercise(g.score(agenda), d => pick(d, wall))
  assert.equal(wall.zone, 'hand')
})

test('Angel Arena funds the selected X, reveals on its last counter and can bottom the card', () => {
  const g = runner()
  const p = add(g, 'angel_arena')
  exercise(g.install(p), d => pick(d, '1₡'))
  assert.equal(p.counters.power, 1)
  assert.equal(g.runner.credits, 29)
  const t = g.runner.deck[0]
  use(g, p, yes)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.deck.at(-1), t)
})

test('Ekomind tracks grip size. Inject pays only for programs. Earthrise Hotel still draws on expiration', () => {
  const g = runner()
  install(g, 'ekomind')
  assert.equal(g.maxMemory(), 0)
  const cards = ['sure_gamble', 'origami', 'sure_gamble', 'cache'].map(id => add(g, id, 'deck'))
  const inject = add(g, 'inject')
  exercise(g.play(inject), pass)
  assert.deepEqual(cards.map(t => t.zone), ['hand', 'discard', 'hand', 'discard'])
  assert.equal(g.runner.credits, 32 - inject.card.cost!)
  assert.equal(g.maxMemory(), 2)
  const hotel = install(g, 'earthrise_hotel')
  for (let i = 0; i < 3; i++) exercise(g.emit('turnStart'), pass)
  assert.equal(g.maxMemory(), 8)
  assert.equal(hotel.zone, 'discard')
})

test('Code Siphon installs a discounted program from the stack before awarding a tag and losing tagged resources', () => {
  const g = runner()
  install(g, 'ice_wall', 'rd')
  const zona = install(g, 'zona_sul_shipping')
  exercise(g.emit('turnStart'), pass)
  use(g, zona)
  const rachel = install(g, 'rachel_beckman')
  const p = add(g, 'd4v1d', 'deck')
  const event = add(g, 'code_siphon')
  exercise(g.play(event), d => d.options.some(o => o.card === p.uid) ? pick(d, p) : yes(d))
  assert.equal(g.runner.credits, 31 - event.card.cost! - Math.max(0, p.card.cost! - 3))
  assert.equal(p.zone, 'installed')
  assert.equal(g.flags['breach:rd'], undefined)
  assert.equal(g.runner.tags, 1)
  assert.equal(rachel.zone, 'discard')
  assert.equal(zona.zone, 'discard')
})

test('Autoscripter grants only one action and expires on a failed run. Origami bonuses multiply', () => {
  const g = runner()
  const script = install(g, 'autoscripter')
  const host = install(g, 'leprechaun')
  for (let i = 0; i < 2; i++) exercise(g.install(add(g, 'origami')), d => pick(d, host))
  assert.equal(g.hosted(host).length, 2)
  assert.equal(g.handSize('runner'), 9)
  assert.equal(g.runner.clicks, 5)
  activate(g, install(g, 'ice_wall', 'hq'))
  exercise(g.makeRun('hq'), pass)
  assert.equal(script.zone, 'discard')
})

test('NRDB 557 · Quetzal and D4v1d break a strong wall; Scrubbed reduces strength only on the first encounter', () => {
  const g = runner()
  const id = identity(g, 'quetzal_free_spirit')
  const david = install(g, 'd4v1d')
  const wall = install(g, 'hadrians_wall', 'hq')
  activate(g, wall)
  const normal = g.strength(wall)
  exercise(g.play(add(g, 'scrubbed')), pass)
  let usedQuetzal = false
  for (const strength of [normal - 2, normal]) {
    exercise(g.makeRun('hq'), d => {
      if (d.phase === 'encounter-ice') {
        assert.equal(g.strength(wall), strength)
        if (d.options.some(o => o.card === id.uid)) {
          assert.equal(usedQuetzal, false, 'Quetzal is available only once per turn')
          usedQuetzal = true
          return pick(d, id)
        }
        if (d.options.some(o => o.card === david.uid)) return pick(d, david)
      }
      return pass(d)
    })
  }
  assert.equal(id.marks.used, g.serial)
  assert.equal(david.counters.power || 0, normal - 2 >= 5 ? 0 : 1)
})

test('Maintenance prevents a second ice install until replaced. Run credits and program credits are restricted', () => {
  const g = runner()
  exercise(g.play(add(g, 'unscheduled_maintenance')))
  install(g, 'ice_wall', 'hq')
  const second = add(g, 'ice_wall')
  assert.equal(g.canInstall(second), false)
  exercise(g.play(add(g, 'net_celebrity')))
  assert.equal(g.canInstall(second), true)
  install(g, 'ghost_runner')
  install(g, 'cybsoft_macrodrive')
  const prog = add(g, 'origami')
  assert.equal(g.money('runner', 'install', prog), g.runner.credits + 1)
  let during = 0
  exercise(g.makeRun('hq'), d => { during = Math.max(during, g.money('runner', 'trash')); return pass(d) })
  assert.equal(during, g.runner.credits + 4)
})

test('Bribery raises the rez cost on approach. Au Revoir pays on jack out', () => {
  const g = runner()
  install(g, 'au_revoir')
  const t = install(g, 'ice_wall', 'hq')
  let raised = 0
  exercise(g.play(add(g, 'bribery')), d => {
    if (!g.run) return pick(d, 'HQ', '3')
    raised = Math.max(raised, g.mod('additionalRezCredits', t))
    if (d.options.some(o => /Jack out/.test(o.label))) return pick(d, /Jack out/)
    return pass(d)
  })
  assert.equal(raised, 3)
  assert.equal(g.runner.credits, 28)
  assert.equal(g.mod('additionalRezCredits', t), 0)
})

test('Priority events clear every tag or pay per success at turn end. Duggar’s uses four actions', () => {
  const g = runner()
  g.runner.tags = 3
  exercise(g.play(add(g, 'paper_tripping')))
  assert.equal(g.runner.tags, 0)
  install(g, 'power_tap')
  exercise(g.play(add(g, 'three_steps_ahead')))
  const before = g.runner.credits
  exercise(g.emit('beforeTrace'))
  exercise(g.makeRun('hq'), pass)
  exercise(g.makeRun('hq'), pass)
  exercise(g.emit('turnEnd'))
  assert.equal(g.runner.credits, before + 5)
  g.runner.clicks = 4
  use(g, install(g, 'duggars'))
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.hand.length, 10)
})
