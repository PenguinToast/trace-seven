import test from 'node:test'
import assert from 'node:assert/strict'
import { InvalidPick, planPicks } from '../../engine/groupPick.ts'
import { add, fixture, label, next, play, put, rez, run } from '../rulings/rigCases.ts'

test('CR 9.9.5a · Shred applies only to the first imminent Corp stop, even if Lucky Charm prevents it', () => {
  for (const branch of ['charm', 'pay', 'decline']) {
    const g = fixture()
    const root = put(g, 'regolith_mining_license', 'new')
    const card = add(g, 'hedge_fund')
    const inner = rez(g, 'palisade', root.server)
    const outer = rez(g, 'palisade', root.server)
    const charm = put(g, 'lucky_charm')
    const shred = add(g, 'shred')
    g.flags['success:hq'] = 1
    let orders = 0, taxes = 0
    play(g.operation(shred, 0), d => {
      if (d.options[0].pickPurpose === 'run') return d.options.findIndex(o => o.mode === root.server)
      if (d.options[0].pickPurpose === 'order') {
        orders++
        assert.equal(g.project('corp').runner.other.find(c => c.uid === shred.uid)?.runLimits?.[0].used, true)
        return d.options.findIndex(o => o.card === (branch === 'charm' ? charm : shred).uid)
      }
      if (d.focus === shred && d.side === 'corp') {
        taxes++
        assert.equal(g.run!.ice, outer)
        return d.options.findIndex(o => o.answer === (branch === 'pay'))
      }
      if (d.focus === charm) {
        assert.equal(g.run!.ice, branch === 'decline' ? inner : outer)
        return d.options.findIndex(o => o.answer)
      }
      return next(d)
    })
    assert.equal(orders, 1)
    assert.equal(taxes, Number(branch !== 'charm'))
    assert.equal(card.zone, branch === 'pay' ? 'discard' : 'hand')
    assert.equal(!!g.flags.success, branch === 'decline')
    assert.ok(!g.rig.includes(charm))
    const view = g.project('runner')
    const sources = branch === 'decline' ? [shred.id, charm.id] : [charm.id]
    assert.deepEqual(view.events?.flatMap(e => e.kind === 'prevent' && e.intercept === 'endRun' ? [e.id] : []), sources)
    assert.deepEqual(view.cascades?.flatMap(c => c.rows[0].prevented?.map(p => p.source) ?? []), sources)
  }
})

test('Daily Casts keeps its rig copy labels across an unrelated install and pays the selected copy', () => {
  const g = fixture(undefined, 'hoshiko_shiro_untold_protagonist')
  const first = put(g, 'daily_casts')
  put(g, 'the_class_act')
  const second = put(g, 'daily_casts')
  second.counters.credit = 4
  g.runner.identity.marks.face = 1
  g.runner.credits = 0
  const flow = g.emit('turnStart')
  const step = flow.next()
  assert.ok(!step.done)
  const payouts = step.value.options.filter(a => a.id === first.id)
  assert.deepEqual(payouts.map(a => [a.card, a.label]), [
    [first.uid, 'Daily Casts · #1'], [second.uid, 'Daily Casts · #2'],
  ])
  flow.next(step.value.options.indexOf(payouts[1]))
  assert.equal(first.counters.credit, 8)
  assert.equal(second.counters.credit, 2)
})

test('Collect skips the expiring Daily Casts copy and leaves Hoshiko pending', () => {
  const g = fixture(undefined, 'hoshiko_shiro_untold_protagonist')
  const first = put(g, 'daily_casts')
  const last = put(g, 'daily_casts')
  const third = put(g, 'daily_casts')
  last.counters.credit = 2
  g.runner.identity.marks.face = 1
  g.runner.credits = 0
  const flow = g.emit('turnStart')
  const start = flow.next()
  assert.ok(!start.done)
  const d = start.value
  const income = d.options.filter(a => a.triggerIncome)
  assert.deepEqual(income.map(a => a.card), [first.uid, third.uid])
  const expiring = d.options.find(a => a.card === last.uid)!
  assert.match(expiring.triggerText!, /Trash this card/)
  assert.throws(() => planPicks(d, [...income, expiring]), InvalidPick)
  const pick = planPicks(d, income)
  const second = flow.next(pick(d, 0))
  assert.ok(!second.done)
  const rest = flow.next(pick(second.value, 1))
  assert.ok(!rest.done)
  assert.equal(g.runner.credits, 4)
  assert.deepEqual(rest.value.options.map(a => a.card), [g.runner.identity.uid, last.uid])
  assert.equal(pick(rest.value, 2), -1)
  assert.equal(flow.next(0).done, true)
  assert.equal(g.runner.credits, 5)
  assert.equal(last.zone, 'discard')
})

test('Hoshiko and Rezeki resolve together unless drawing first would save a credit', () => {
  for (const first of ['automatic', 'draw', 'income']) {
    const g = fixture(undefined, 'hoshiko_shiro_untold_protagonist')
    g.runner.identity.marks.face = 1
    const income = put(g, 'rezeki')
    g.runner.credits = Number(first === 'automatic')
    const top = g.runner.deck[0]
    let orders = 0
    play(g.emit('turnStart'), d => {
      orders++
      return d.options.findIndex(o => o.card === (first === 'draw' ? g.runner.identity : income).uid)
    })
    assert.equal(orders, Number(first !== 'automatic'))
    assert.equal(g.runner.credits, Number(first !== 'income'))
    assert.ok(g.runner.hand.includes(top))
  }
})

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
  for (const first of [undefined, 'spent', 'joy_ride', 'zenit_chip_jz_2mj']) {
    const g = fixture()
    add(g, 'sure_gamble') // Zenit Chip deals damage when installed.
    put(g, 'zenit_chip_jz_2mj')
    if (first) put(g, 'the_class_act')
    if (first === 'spent') play(g.draw('runner', 1))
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
    assert.equal(orders, first && first !== 'spent' ? 1 : 0)
    assert.equal(lookedAt, first === 'joy_ride' ? 6 : first === 'zenit_chip_jz_2mj' ? 2 : 0)
    assert.equal(g.runner.hand.length, first === 'spent' ? 7 : 6)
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
    return d.side === 'corp' ? d.options.findIndex(o => o.answer === false) : next(d)
  })
  assert.equal(orders, 0)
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
    assert.equal(orders, 0)
    assert.equal(g.runner.credits, hardware === 'bling' ? 5 : 7)
  }
})
