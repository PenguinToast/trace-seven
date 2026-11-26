import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, label, next, play, put, run } from '../rulings/rigCases.ts'

test('Sable, Info Bounty and Tunnel Vision identify a single mark alongside Rezeki income', () => {
  const g = fixture(undefined, 'nyusha_sable_sintashta_symphonic_prodigy')
  put(g, 'info_bounty')
  put(g, 'tunnel_vision')
  put(g, 'rezeki')
  const before = g.runner.credits
  play(g.emit('turnStart'), d => assert.fail(d.prompt))
  assert.equal(g.runner.credits, before + 1)
  assert.equal(g.servers.filter(s => g.flags['mark:' + s.id]).length, 1)
  assert.equal(g.project('runner').log.filter(s => s.startsWith('Mark ·')).length, 1)
})

test('Muslihat keeps the reveal choice after a routine Daily Casts payout', () => {
  for (const reveal of [true, false]) {
    const g = fixture(undefined, 'muslihat_multifarious_marketeer')
    const income = put(g, 'daily_casts')
    const top = add(g, 'cleaver', 'deck')
    const before = g.runner.credits
    let prompts = 0
    play(g.emit('turnStart'), d => {
      prompts++
      assert.equal(g.runner.credits, before + 2)
      assert.match(d.prompt!, /Reveal Cleaver/)
      return label(d, reveal ? /^Yes$/ : /^No$/)
    })
    assert.equal(prompts, 1)
    assert.equal(income.counters.credit, 6)
    assert.equal(top.zone, reveal ? 'hand' : 'deck')
    assert.equal(g.project('corp').log.some(s => s.includes('Cleaver')), reveal)
  }
})

test('Joy Ride and Zenit Chip draw automatically unless The Class Act can change the first draw', () => {
  for (const first of [undefined, 'joy_ride', 'zenit_chip_jz_2mj']) {
    const g = fixture()
    add(g, 'sure_gamble') // Zenit Chip deals damage when installed.
    put(g, 'zenit_chip_jz_2mj')
    if (first) put(g, 'the_class_act')
    const r = run(g, undefined, 'rd')
    r.source = add(g, 'joy_ride', 'discard')
    r.flags.useSource = 1
    g.flags['success:rd'] = 1
    let orders = 0, lookedAt = 0
    const sixth = g.runner.deck[5]
    play(g.emit('success'), d => {
      if (d.prompt === 'Resolve which ability first?') {
        orders++
        return d.options.findIndex(o => o.id === first)
      }
      lookedAt = d.options.length
      return d.options.length - 1
    })
    assert.equal(orders, first ? 1 : 0)
    assert.equal(lookedAt, !first ? 0 : first === 'joy_ride' ? 6 : 2)
    assert.equal(g.runner.hand.length, 6)
    assert.equal(g.runner.hand.includes(sixth), first !== 'joy_ride')
  }
})

test('The Nihilist is quiet without viruses, but Fermenter can make its cost payable', () => {
  const empty = fixture()
  put(empty, 'the_nihilist')
  const income = put(empty, 'smartware_distributor')
  income.counters.credit = 1
  play(empty.emit('turnStart'), d => assert.fail(d.prompt))
  assert.equal(income.counters.credit, 0)

  const g = fixture()
  const virus = put(g, 'fermenter')
  put(g, 'the_nihilist')
  assert.equal(virus.counters.virus, 1)
  let orders = 0
  play(g.emit('turnStart'), d => {
    if (d.prompt === 'Resolve which ability first?') {
      orders++
      return label(d, /Fermenter/)
    }
    return d.side === 'corp' ? label(d, /^No$/) : next(d)
  })
  assert.equal(orders, 1)
  assert.equal(virus.counters.virus, 0)
  assert.equal(g.runner.hand.length, 2)
})

test('Hoshiko flips automatically with an empty Bling but can enable Supercorridor', () => {
  for (const hardware of ['bling', 'supercorridor']) {
    const g = fixture(undefined, 'hoshiko_shiro_untold_protagonist')
    put(g, hardware, undefined, d => label(d, /^No$/))
    g.flags.accessed = 1
    g.runner.credits = 3
    g.corp.credits = 5
    let orders = 0
    play(g.emit('turnEnd'), d => {
      if (d.focus) return label(d, /^Yes$/)
      orders++
      return label(d, /Hoshiko/)
    })
    assert.equal(g.runner.identity.marks.face, 1)
    assert.equal(orders, hardware === 'bling' ? 0 : 1)
    assert.equal(g.runner.credits, hardware === 'bling' ? 5 : 7)
  }
})
