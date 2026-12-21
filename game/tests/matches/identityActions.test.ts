import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, identity, install, live, start } from '../rulings/corpRulingsHelpers.ts'
import { answer, prompt, turn } from './choices.ts'
import { actions, move, ruleAt } from './driver.ts'

for (const id of ['the_zwicky_group_invisible_hands', 'nuvem_sa_law_of_the_land'])
  test(id + ' checks the top card only after resolving Hedge Fund', () => {
    for (const accept of [true, false]) {
      const g = fixture()
      identity(g, id)
      const op = add(g, 'hedge_fund')
      start(g)
      const top = g.corp.deck[0]
      move(g, a => a.kind === 'play' && a.card === op.uid)
      answer(g, accept ? 'yes' : 'no')
      assert.equal(top.zone, !accept ? 'deck' : id.startsWith('the') ? 'hand' : 'discard')
      assert.equal(g.corp.credits, id.startsWith('nuvem') && accept ? 11 : 9)
    }
  })

for (const id of ['bangun_when_disaster_strikes', 'a_teia_ip_recovery', 'asa_group_security_through_vigilance'])
  test(id + ' offers its special install in a remote', () => {
    for (const accept of [false, true]) {
      const g = fixture()
      identity(g, id)
      const target = add(g, 'offworld_office'),
        ice = add(g, 'ice_wall')
      start(g)
      move(g, a => a.kind === 'play' && a.card === target.uid)
      if (id.startsWith('bangun')) {
        answer(g, accept ? 'yes' : 'no')
        assert.equal(!!target.faceup, accept)
      } else {
        answer(g, accept ? ice : 'decline')
        assert.equal(ice.zone, accept ? 'installed' : 'hand')
        if (accept) assert.equal(target.server === ice.server, id.startsWith('asa'))
      }
    }
  })

test('419 sees the new ice only if both players allow it', () => {
  for (const result of ['expose', 'pay', 'no']) {
    const g = fixture(true),
      id = '419_amoral_scammer'
    identity(g, id)
    const t = add(g, 'ice_wall')
    start(g)
    move(g, a => a.kind === 'play' && a.card === t.uid && a.server === 'hq')
    answer(g, result !== 'no' ? 'yes' : 'no')
    if (result !== 'no') {
      assert.equal(ruleAt(g), id + '/pay')
      answer(g, result === 'pay' ? 'yes' : 'no')
    }
    assert.equal(g.decisionState().choice.choose, 'action')
    assert.equal(
      g.project('runner').log.some(l => l.includes(t.card.title)),
      result === 'expose',
    )
    assert.equal(g.corp.credits, result === 'pay' ? 4 : 5)
  }
})

test('Hayley can buy a second hardware for one click or leave it in the grip', () => {
  for (const take of [true, false]) {
    const g = fixture()
    identity(g, 'hayley_kaplan_universal_scholar')
    g.active = 'runner'
    const t = add(g, 'akamatsu_mem_chip'),
      u = add(g, 'akamatsu_mem_chip')
    start(g)
    move(g, a => a.kind === 'play' && a.card === t.uid)
    answer(g, take ? u : 'decline')
    assert.equal(u.zone, take ? 'installed' : 'hand')
    assert.equal(g.runner.credits, take ? 3 : 4)
    assert.equal(g.runner.clicks, 3)
  }
})

test('Topan installs an icebreaker at a discount and suffers meat damage', () => {
  const g = fixture(),
    t = add(g, 'cleaver')
  const me = identity(g, 'topan_ormas_leader')
  g.active = 'runner'
  start(g)
  const before = g.runner.hand.length
  move(g, a => a.card === me.uid)
  answer(g, t)
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 7 - t.card.cost!)
  assert.equal(g.runner.hand.length, before - 2)
})

test('Kabonesa Wu can fail to find, or rent two breakers and remove both at turn end', () => {
  const g = fixture(true)
  const me = identity(g, 'kabonesa_wu_netspace_thrillseeker')
  const t = add(g, 'cleaver', 'deck'),
    other = add(g, 'unity', 'deck')
  g.active = 'runner'
  g.runner.credits = 10
  start(g)
  for (const choice of ['decline', t, other]) {
    move(g, a => a.card === me.uid)
    answer(g, choice)
  }
  assert.equal(g.runner.credits, 12 - t.card.cost! - other.card.cost!)
  prompt(g, me.id)
  answer(g, other)
  assert.ok(t.marks.removed && other.marks.removed)
})

test('Saraswati installs with advancement in either an existing or a new remote', () => {
  for (const existing of [false, true]) {
    const g = fixture(),
      wall = install(g, 'ice_wall', 'new')
    const me = identity(g, 'saraswati_mnemonics_endless_exploration')
    const t = add(g, 'offworld_office')
    start(g)
    move(g, a => a.card === me.uid)
    answer(g, t, existing ? 'existing-remote' : 'new-remote')
    assert.equal(t.server === wall.server, existing)
    assert.equal(t.counters.advancement, 1)
    assert.equal(g.corp.credits, 4)
  }
})

for (const take of [true, false])
  test('Synapse removes a tag and gains two credits ' + (take ? 'with' : 'without') + ' an install', () => {
    const g = fixture(),
      me = identity(g, 'synapse_global_faster_than_thought')
    const t = add(g, 'ice_wall')
    g.runner.tags = 1
    start(g)
    move(g, a => a.card === me.uid)
    if (take) answer(g, t, 'hq')
    else answer(g, 'decline')
    assert.equal(g.runner.tags, 0)
    assert.equal(g.corp.clicks, 2)
    assert.equal(g.corp.credits, 7)
    assert.equal(t.server === 'hq', take)
  })

test('A first tag triggers both Reality Plus and Sebastião in active player order', () => {
  for (const gain of [true, false]) {
    const g = fixture()
    identity(g, 'nbn_reality_plus')
    identity(g, 'sebastiao_souza_pessoa_activist_organizer')
    const resource = add(g, 'kati_jones'),
      op = add(g, 'sea_source')
    g.flags.success = 1
    start(g)
    move(g, a => a.kind === 'play' && a.card === op.uid)
    answer(g, 0, 0)
    const hand = g.corp.hand.length,
      credits = g.corp.credits
    answer(g, gain ? 'gain' : 'draw', gain ? resource : 'decline')
    assert.equal(g.corp.hand.length, hand + (gain ? 0 : 2))
    assert.equal(g.corp.credits, credits + (gain ? 2 : 0))
    assert.equal(g.runner.tags, 1)
    assert.equal(resource.zone, gain ? 'installed' : 'hand')
  }
})

test('Ob can skip a search, fail to find, leave ice unrezzed or pay its additional cost', () => {
  for (const pick of ['pass', 'decline', 'install', 'rez']) {
    const g = fixture(true)
    const old = live(g, 'ansel_1_0', 'rd'),
      next = add(g, 'piranhas', 'deck')
    add(g, 'hedge_fund', 'deck')
    identity(g, 'ob_superheavy_logistics_extract_export_excel')
    const op = add(g, 'liquidation')
    start(g)
    move(g, a => a.card === op.uid && a.kind === 'play')
    answer(g, old)
    assert.equal(old.zone, 'discard')
    answer(g, pick === 'pass' ? 'no' : 'yes')
    if (pick !== 'pass') assert.ok(actions(g).some(a => a.card === next.uid))
    const installs = pick === 'install' || pick === 'rez'
    if (pick === 'decline') answer(g, 'decline')
    if (installs) {
      answer(g, next)
      assert.equal(g.decisionState().choice.choose, 'install-destination')
      answer(g, 'hq', pick === 'rez' ? 'yes' : 'no')
    }
    assert.equal(next.zone, installs ? 'installed' : 'deck')
    assert.equal(!!next.rezzed, pick === 'rez')
    assert.equal(g.corp.badPub, Number(pick === 'rez'))
    assert.equal(g.corp.credits, 7)
  }
})

test('Hyoubu can reveal a single card from either private Runner zone for a credit', () => {
  for (const pile of ['grip', 'stack']) {
    const g = fixture(true),
      me = identity(g, 'hyoubu_institute_absolute_clarity')
    start(g)
    const expected = pile === 'grip' ? [...g.runner.hand] : [g.runner.deck[0]]
    answer(g, me, pile)
    assert.equal(g.corp.credits, 6)
    assert.ok(expected.some(t => g.project('corp').log.some(l => l.includes(t.card.title))))
  }
})

test('Mirrormorph offers another distinct action, a credit, or no bonus', () => {
  for (const result of ['gain', 'action', 'decline']) {
    const g = fixture(),
      me = identity(g, 'mirrormorph_endless_iteration')
    const t = add(g, 'offworld_office')
    start(g)
    move(g, a => a.kind === 'credit')
    move(g, a => a.kind === 'draw')
    answer(g, t)
    assert.equal(ruleAt(g), me.id + '/credit-or-distinct-action')
    answer(g, result)
    if (result === 'action') {
      assert.ok(actions(g).some(a => a.kind === 'advance' && a.card === t.uid))
      assert.ok(!actions(g).some(a => a.kind === 'credit' || a.kind === 'draw'))
      move(g, a => a.kind === 'advance' && a.card === t.uid)
    }
    assert.equal(g.corp.credits, result === 'gain' ? 7 : result === 'action' ? 5 : 6)
    assert.equal(!!t.counters.advancement, result === 'action')
  }
})

for (const id of [
  'haas_bioroid_engineering_the_future',
  'near_earth_hub_broadcast_center',
  'weyland_consortium_built_to_last',
  'weyland_consortium_building_a_better_world',
])
  test(id + ' receives its economic or card bonus on the qualifying action', () => {
    const g = fixture(),
      t = add(g, 'offworld_office'),
      op = add(g, 'hedge_fund')
    identity(g, id)
    start(g)
    const count = g.corp.hand.length
    if (id.endsWith('_world')) {
      answer(g, op)
      assert.equal(g.corp.credits, 10)
    } else {
      answer(g, t)
      if (id.endsWith('_last')) move(g, a => a.kind === 'advance' && a.card === t.uid)
      assert.equal(g.corp.credits, id.startsWith('near') ? 5 : 6)
      assert.equal(g.corp.hand.length, id.startsWith('near') ? count : count - 1)
    }
  })

test('Palana gains only one credit from Vic drawing twice and the tag is removed', () => {
  const g = fixture()
  identity(g, 'palana_foods_sustainable_growth')
  const me = identity(g, 'virtual_intelligence_p_i_you_can_call_me_vic')
  g.runner.tags = 1
  g.active = 'runner'
  start(g)
  answer(g, me)
  move(g, a => a.kind === 'draw')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.hand.length, 7)
  assert.equal(g.corp.credits, 6)
  assert.equal(g.runner.credits, 4)
})

for (const id of [
  'az_mccaffrey_mechanical_prodigy',
  'hiram_0mission_svensson_shadow_of_the_past',
  'armand_geist_walker_tech_lord',
  'exile_streethawk',
  'noise_hacker_extraordinaire',
])
  test(id + ' observes Clone Chip and the virus installed from the heap', () => {
    const g = fixture(true)
    const chip = add(g, 'clone_chip'),
      t = add(g, 'leech', 'discard')
    const top = add(g, 'hedge_fund', 'deck')
    identity(g, id)
    g.active = 'runner'
    start(g)
    answer(g, chip)
    assert.equal(g.runner.credits, 5 - chip.card.cost! + Number(id.startsWith('az')))
    const views = () => g.project('runner').log.filter(line => line.includes(top.card.title)).length
    if (id.startsWith('hiram')) assert.ok(views() > 0)
    const peeks = views(),
      grip = g.runner.hand.length
    answer(g, chip)
    if (ruleAt(g).includes('clone_chip')) answer(g, t)
    assert.equal(chip.zone, 'discard')
    assert.equal(t.zone, 'installed')
    if (id.startsWith('hiram')) assert.ok(views() > peeks)
    if (id.startsWith('noise')) assert.equal(top.zone, 'discard')
    if (id.startsWith('exile') || id.startsWith('armand')) assert.equal(g.runner.hand.length, grip + 1)
  })

for (const id of ['nuvem_sa_law_of_the_land', 'au_co_the_gold_standard_in_clones'])
  test(id + ' benefits from expending Tree Line from HQ', () => {
    const g = fixture(),
      wall = install(g, 'ice_wall', 'rd')
    const me = identity(g, id)
    const tree = add(g, 'tree_line')
    start(g)
    const top = g.corp.deck[0]
    move(g, a => a.card === tree.uid && a.kind === 'expend')
    if (id.startsWith('nuvem')) {
      answer(g, 'yes')
      assert.equal(top.zone, 'discard')
      assert.equal(g.corp.credits, 6)
    } else assert.equal(me.counters.power, 1)
    assert.equal(wall.counters.advancement, 3)
    assert.equal(tree.zone, 'discard')
  })

test('Ken and Azmari both react when the named event type matches a run event', () => {
  const g = fixture(),
    corp = identity(g, 'azmari_edtech_shaping_the_future')
  identity(g, 'ken_express_tenma_disappeared_clone')
  const event = add(g, 'inside_job')
  prompt(g, corp.id)
  answer(g, 'event')
  turn(g, 'runner')
  const before = g.corp.credits
  answer(g, event)
  assert.equal(g.runner.credits, 6 - event.card.cost!)
  assert.equal(g.corp.credits, before + 2)
})
