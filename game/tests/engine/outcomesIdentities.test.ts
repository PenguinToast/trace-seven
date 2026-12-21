import test from 'node:test'
import assert from 'node:assert/strict'
import { act } from '../rulings/actionCases.ts'
import { add, fixture, label, next, options, play, put, rez, use } from '../rulings/rigCases.ts'
import { registry } from '../../registry.ts'
import { link } from '../../engine/cards/shared/events.ts'

test('Earth Station changes which server is taxed until the Runner succeeds on HQ', () => {
  const g = fixture('earth_station_sea_headquarters')
  const id = g.corp.identity
  const flip = { caption: 'Flip identity', clickCost: 1 }
  assert.deepEqual(g.project('corp').corp.identityAbility, flip)
  const site = put(g, 'nico_campaign', 'new').server!
  play(g.makeRun('hq'))
  assert.equal(g.runner.credits, 29)
  g.active = 'corp'
  use(g, id)
  assert.equal(g.corp.clicks, 3)
  assert.equal(options(g, id).length, 0)
  assert.equal(g.project('corp').corp.identityAbility, undefined)
  assert.ok(!g.installServers(add(g, 'palisade')).some(s => s.id === 'new'))
  g.active = 'runner'
  play(g.makeRun(site), d => d.phase === 'access' ? label(d, /Leave/) : next(d))
  assert.equal(g.runner.credits, 23)
  assert.ok(id.marks.face)
  play(g.makeRun('hq'))
  assert.equal(g.runner.credits, 23)
  assert.ok(!id.marks.face)
  // The front is visible again even though the Runner still has the turn.
  assert.deepEqual(g.project('corp').corp.identityAbility, flip)
})

test('Epiphany earns one power whether a theft or a batch of trashes happens first', () => {
  for (const first of ['steal', 'trash', 'blanked-steal']) {
    const g = fixture('epiphany_analytica_nations_undivided')
    const a = add(g, 'offworld_office')
    const targets = [put(g, 'nico_campaign', 'new'), put(g, 'palisade', 'archives')]
    if (first === 'trash') play(g.trashMany(targets, 'runner'))
    if (first === 'blanked-steal') play(g.play(add(g, 'direct_access')))
    else play(g.makeRun('hq'))
    assert.equal(a.zone, 'scored')
    if (first !== 'trash') play(g.trashMany(targets, 'runner'))
    assert.equal(g.corp.identity.counters.power ?? 0, first === 'blanked-steal' ? 0 : 1)
  }
})

test('Hoshiko flips on access, draws for a credit next turn, and flips back without access', () => {
  const g = fixture(undefined, 'hoshiko_shiro_untold_protagonist')
  const id = g.runner.identity
  play(g.makeRun('rd'))
  play(g.emit('turnEnd'))
  assert.equal(link(g), 1)
  assert.ok(g.subtype(id, 'digital'))
  assert.ok(!g.subtype(id, 'natural'))
  assert.ok(id.marks.face)
  assert.equal(g.runner.credits, 32)
  g.flags.accessed = 0
  play(g.emit('turnStart'))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.credits, 31)
  play(g.emit('turnEnd'))
  assert.equal(link(g), 0)
  assert.ok(g.subtype(id, 'natural'))
  assert.ok(!g.subtype(id, 'digital'))
  assert.ok(!id.marks.face)
})

test('Hyoubu gets one credit even if the first reveal is the cost to expend Descent', () => {
  const g = fixture('hyoubu_institute_absolute_clarity')
  g.active = 'corp'
  const ice = add(g, 'descent')
  play(registry.descent.handAbilities!(g, ice, 'corp', 'action')[0].exec!())
  assert.equal(g.corp.credits, 30)
  assert.ok(ice.faceup && ice.zone === 'discard')
  const top = add(g, 'cleaver', 'deck')
  const grip = add(g, 'overclock')
  for (const from of [/Grip/, /Stack/]) use(g, g.corp.identity, 'action', d => label(d, from))
  assert.equal(g.corp.credits, 30)
  assert.equal(g.corp.clicks, 1)
  assert.equal(g.runner.deck[0], top)
  assert.equal(g.runner.hand[0], grip)
  for (const card of [top, grip])
    assert.ok(g.project('corp').log.some(line => line.includes('reveals ' + card.card.title)))
})

test('Descent shuffles agendas from both HQ and Archives before Nuvem inspects R&D', () => {
  const g = fixture('nuvem_sa_law_of_the_land')
  g.active = 'corp'
  const ice = add(g, 'descent')
  const agendas = [add(g, 'offworld_office'), add(g, 'send_a_message', 'discard')]
  act(g)
  const before = g.corp.credits
  const drawn = g.corp.deck[0]
  let trashed
  act(g, 'Expend Descent', d => {
    if (d.prompt?.startsWith('Trash ') && d.prompt.endsWith('from R&D?')) {
      assert.ok(agendas.every(a => a.zone === 'deck'))
      trashed = g.corp.deck[0]
    }
    return next(d)
  })
  assert.equal(drawn.zone, 'hand')
  assert.ok(ice.faceup && ice.zone === 'discard')
  assert.ok(trashed && g.corp.discard.includes(trashed))
  assert.equal(g.corp.credits, before + 1)
  const shown = g.project('runner').events!.filter(e => e.kind === 'reveal')
  assert.deepEqual(shown.map(e => e.ids), [[ice.id], ...agendas.map(t => [t.id])])
  assert.deepEqual(shown.map(e => e.from), ['hand', undefined, undefined])
})

test('Muslihat can take a run event or breaker and keeps other inspected cards private', () => {
  for (const id of ['overclock', 'cleaver', 'buffer_drive']) {
    const g = fixture(undefined, 'muslihat_multifarious_marketeer')
    const q = add(g, id, 'deck')
    play(g.emit('turnStart'))
    const taken = id !== 'buffer_drive'
    assert.equal(q.zone, taken ? 'hand' : 'deck')
    assert.equal(g.project('corp').log.some(line => line.includes(q.card.title)), taken)
    const publicEvent = g.project('corp').events?.find(e => e.kind === 'reveal')
    assert.deepEqual(publicEvent?.ids, taken ? [id] : undefined)
  }
})

test('Nebula earns a credit after an operation and only flips back on HQ or R&D success', () => {
  const g = fixture('nebula_talent_management_making_stars')
  const id = g.corp.identity
  g.active = 'corp'
  play(g.emit('actionEnd'))
  assert.ok(!id.marks.face)
  play(g.play(add(g, 'hedge_fund')))
  play(g.emit('actionEnd'))
  assert.equal(g.corp.credits, 35)
  assert.ok(id.marks.face)
  g.active = 'runner'
  play(g.makeRun('archives'))
  assert.ok(id.marks.face)
  play(g.makeRun('rd'))
  assert.ok(!id.marks.face)
})

test('PT Untaian checks HQ size and can advance only an unrezzed advanceable card', () => {
  const g = fixture('pt_untaian_lifes_building_blocks')
  g.active = 'corp'
  const a = put(g, 'offworld_office', 'new')
  put(g, 'nico_campaign', 'new')
  rez(g, 'akhet')
  for (let i = 0; i < 4; i++) add(g, 'hedge_fund')
  play(g.emit('turnEnd'))
  assert.ok(!a.counters.advancement)
  g.move(g.corp.hand[0], 'discard')
  play(g.emit('turnEnd'), d => {
    assert.deepEqual(d.options.filter(o => o.card).map(o => o.card), [a.uid])
    return next(d)
  })
  assert.equal(a.counters.advancement, 1)
  assert.equal(g.corp.credits, 29)
})

test('Vic and Synapse Global both remove tags, triggering the free install only once per turn', () => {
  for (const side of ['runner', 'corp'] as const) {
    const g = fixture('synapse_global_faster_than_thought', 'virtual_intelligence_p_i_you_can_call_me_vic')
    g.active = side
    g.runner.tags = 2
    put(g, 'tithe', 'hq')
    const ice = add(g, 'palisade')
    use(g, g[side].identity)
    assert.equal(g[side].clicks, 3)
    assert.equal(g.runner.tags, 1)
    assert.equal(ice.server, 'hq')
    if (side === 'runner') {
      assert.equal(g.runner.hand.length, 1)
      assert.equal(g.runner.credits, 29)
      assert.equal(g.corp.credits, 30)
      assert.equal(options(g, g.runner.identity).length, 0)
    } else {
      const second = add(g, 'palisade')
      use(g, g.corp.identity)
      assert.equal(g.corp.credits, 34)
      assert.equal(second.zone, 'hand')
      assert.equal(options(g, g.corp.identity).length, 0)
    }
  }
})

test('identity activations distinguish spending a turn limit from an unaffordable or repeatable ability', () => {
  const g = fixture('synapse_global_faster_than_thought', 'virtual_intelligence_p_i_you_can_call_me_vic')
  const vic = g.runner.identity
  g.runner.credits = 0
  assert.equal(options(g, vic).length, 0)
  assert.equal(g.project('runner').runner.identityAbility?.used, undefined)
  assert.equal(g.project('corp').runner.identityAbility, undefined)
  g.runner.credits = 1
  const [activate] = options(g, vic)
  const terms = g.project('runner').runner.identityAbility
  assert.equal(terms?.clickCost, 1)
  assert.equal(terms?.creditCost, 1)
  play(activate.exec!())
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.project('runner').runner.identityAbility?.used, true)
  g.runner.credits = 1
  assert.equal(options(g, vic).length, 0)
  g.serial++
  assert.equal(g.project('runner').runner.identityAbility?.used, undefined)
  assert.equal(options(g, vic).length, 1)

  g.active = 'corp'
  g.runner.tags = 2
  use(g, g.corp.identity)
  assert.equal(g.project('corp').corp.identityAbility?.used, undefined)
  assert.equal(options(g, g.corp.identity).length, 1)
})
