import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { choiceValue, type Decision, type Piece } from '../../engine/api.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { cardPool } from '../../engine/cardPool.ts'
import { add, dynamic, fixture, label, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { reopen } from './restore.ts'

test('CR 9.8.6b · Grappling Hook can leave an already broken subroutine to break the rest', () => {
  const puzzle = {
    ...findPuzzle('pressure-test')!, clicks: 3, rig: ['grappling_hook', 'grappling_hook'],
    servers: [{ id: 'hq', ice: ['heimdall_1_0'], root: [] }],
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('two-hooks', corp, runner, undefined, puzzle)
  g.upgradeMenu('two-hooks', 0)
  const actions = () => g.project('runner').actions
  g.apply('runner', actions().find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const [first, second] = g.rig
  const choices = actions().filter(a => a.card === first.uid)
  assert.equal(choices.length, 3)
  assert.equal(new Set(choices.map(a => a.key)).size, 3)
  g.apply('runner', choices.find(a => a.label.includes('#1'))!.key)
  assert.deepEqual(g.run!.subs.map(s => s.broken), [false, true, true])
  assert.equal(first.zone, 'discard')
  const rest = actions().filter(a => a.card === second.uid)
  assert.equal(rest.length, 2)
  for (const offer of rest) {
    const back = reopen(g)
    assert.deepEqual(back.menu(), g.menu())
    const rows = back.run!.subs
    back.apply('runner', offer.key)
    assert.ok(rows.every(s => s.broken))
    assert.equal(back.runner.discard.filter(p => p.id === 'grappling_hook').length, 2)
    assert.equal(back.runner.core, 0)
  }
})

// Verify the choice was actually made. Otherwise an effect that never
// triggered would look like a successful decline.
function decision(program: Piece, pick: RegExp | boolean) {
  let asked = 0
  return {
    answer(d: Decision) {
      if (d.focus === program) {
        const i = typeof pick === 'boolean' ? d.options.findIndex(o => o.answer === pick) : label(d, pick)
        if (i >= 0) { asked++; return i }
      }
      return next(d)
    },
    check(n = 1) { assert.equal(asked, n, program.id) },
  }
}

for (const [id, defense, cost] of [
  ['curupira', 'ice_wall', 'power'],
  ['femme_fatale', 'ice_wall', 'credit'],
  ['physarum_entangler', 'quandary', 'credit'],
  ['laser_pointer', 'ice_wall', 'trash'],
  ['afterimage', 'cobra', 'stealth'],
]) {
  test(id + ' can leave the ice unbypassed without paying the optional cost', () => {
    for (const accept of [false, true]) {
      const g = fixture(), ice = rez(g, defense), p = put(g, id)
      const stealth = cost === 'stealth' ? put(g, 'penumbral_toolkit') : undefined
      if (cost === 'power') p.counters.power = 3
      const r = run(g, ice), choice = decision(p, accept)
      // A gained subtype counts for Laser Pointer just like a printed one.
      if (cost === 'trash') r.flags['runType:observer:' + ice.uid] = 1
      r.phase = 'encounter-ice'
      play(g.emit('encounter', ice), choice.answer)
      choice.check()
      assert.equal(!!r.flags.bypass, accept)
      assert.equal(g.runner.credits, accept && cost === 'credit' ? 29 : 30)
      if (stealth) assert.equal(stealth.counters.credit, accept ? 2 : 4)
      if (cost === 'power') assert.equal(p.counters.power, accept ? 0 : 3)
      assert.equal(p.zone, accept && cost === 'trash' ? 'discard' : 'installed')
    }
  })
}

test('A heap breaker can stay in the heap until the next eligible encounter', () => {
  for (const [id, defense] of [['paperclip', 'ice_wall'], ['mkultra', 'cobra'], ['black_orchestra', 'quandary']]) {
    const g = fixture(), ice = rez(g, defense), p = add(g, id, 'discard')
    for (const accept of [false, true]) {
      const r = run(g, ice), choice = decision(p, accept)
      r.phase = 'encounter-ice'
      play(g.emit('encounter', ice), choice.answer)
      choice.check()
      assert.equal(p.zone, accept ? 'installed' : 'discard')
      assert.equal(g.runner.credits, accept ? 30 - p.card.cost! : 30)
    }
  }
})

test('Each successful-run reward may be declined and taken on a later run', () => {
  for (const [id, counter, amount] of [
    ['bankroll', 'credit', 1], ['upya', 'power', 1], ['musaazi', 'virus', 1],
    ['yusuf', 'virus', 1], ['plague', 'virus', 2],
  ] as const) {
    const g = fixture(), p = put(g, id, undefined, d => label(d, /^R&D$/))
    for (const accept of [false, true]) {
      const choice = decision(p, accept)
      play(g.makeRun('rd'), choice.answer)
      choice.check()
      assert.equal(p.counters[counter] ?? 0, accept ? amount : 0, id)
      assert.equal(g.runner.credits, 30)
    }
  }
})

test('Passing on a turn-start program leaves its credits, counters, and source intact', () => {
  for (const id of ['hyperdriver', 'algernon', 'deep_thought', 'trypano', 'tracker', 'mammon', 'god_of_war', 'darwin', 'read_write_share']) {
    const g = fixture(), ice = rez(g, 'ice_wall'), p = put(g, id)
    if (id === 'deep_thought') p.counters.virus = 3
    if (id === 'trypano') p.counters.virus = 4
    const grip = add(g, 'sure_gamble'), counters = { ...p.counters }
    const choice = decision(p, id === 'mammon' ? /^0₡/ : ['tracker', 'read_write_share'].includes(id) ? /Decline|Skip draw/ : false)
    play(g.emit('turnStart'), choice.answer)
    choice.check()
    if (id === 'algernon') play(g.emit('turnEnd')) // No run. It stays because the credit payment was declined.
    for (const t of ['virus', 'power']) assert.equal(p.counters[t] ?? 0, counters[t] ?? 0, id)
    assert.equal(g.runner.clicks, 4)
    assert.equal(g.runner.credits, 30)
    assert.equal(p.zone, 'installed')
    assert.equal(ice.zone, 'installed')
    if (id === 'tracker') assert.equal(options(g, p).length, 0)
    if (id === 'deep_thought') assert.ok(!g.project('runner').events?.some(e => e.kind === 'look'))
    assert.equal(g.runner.tags, 0)
    assert.equal(grip.zone, 'hand')
    assert.equal(g.hosted(p).length, 0)
  }
})

test('RNG Key supports declining, missing and either matching reward', () => {
  for (const outcome of ['Decline', 'miss', 'draw', 'credit']) {
    const g = fixture(), p = put(g, 'rng_key')
    const guess = decision(p, outcome === 'Decline' ? /^Decline$/ : outcome === 'miss' ? /^0$/ : /^5$/)
    const reward = decision(p, outcome === 'draw' ? /^Draw/ : /^Gain/)
    play(g.makeRun('rd'), d => label(d, /^Draw/) >= 0 ? reward.answer(d) : guess.answer(d))
    guess.check()
    assert.equal(!!g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes('hedge_fund')), outcome !== 'Decline')
    reward.check(outcome === 'credit' || outcome === 'draw' ? 1 : 0)
    assert.equal(g.runner.credits, outcome === 'credit' ? 33 : 30)
    assert.equal(g.runner.hand.length, outcome === 'draw' ? 2 : 0)
  }
})

test('Baker can stay on Archives or spend one stealth credit to approach either central', () => {
  for (const [server, pick] of [['archives', /^Stay/], ['hq', /^HQ/], ['rd', /^R&D/]] as const) {
    const g = fixture(), p = put(g, 'baker'), credits = put(g, 'ghost_runner')
    rez(g, 'ice_wall', 'hq')
    rez(g, 'ice_wall', 'rd')
    // A root card keeps the last Corp rez window open. Answer Baker's
    // question after that window rather than committing a preview.
    put(g, 'manegarm_skunkworks', 'hq')
    g.corp.credits = 0
    const choice = decision(p, pick)
    use(g, p, 'action', d => d.options.some(o => o.earlyAnswer) ? next(d) : choice.answer(d))
    choice.check()
    assert.equal(g.flags['success:' + server], 1)
    assert.equal(g.flags.success, 1)
    assert.equal(credits.counters.credit, server === 'archives' ? 3 : 2)
    assert.equal(g.runner.credits, 30)
  }
})

test('Passing unrezzed ice offers the Runner a choice and False Echo gives the Corp both responses', () => {
  for (const reply of ['decline', 'rez', 'return']) {
    const g = fixture(), p = put(g, 'false_echo'), ice = put(g, 'ice_wall', 'hq')
    run(g, ice)
    const runner = decision(p, reply !== 'decline')
    let replies = 0
    play(g.emit('passIce', ice), d => {
      if (d.side !== 'corp') return runner.answer(d)
      replies++
      return label(d, reply === 'rez' ? /^Rez/ : /^Return/)
    })
    runner.check()
    assert.equal(replies, reply === 'decline' ? 0 : 1)
    assert.equal(p.zone, reply === 'decline' ? 'installed' : 'discard')
    assert.equal(ice.zone, reply === 'return' ? 'hand' : 'installed')
    assert.equal(!!ice.rezzed, reply === 'rez')
    assert.equal(g.corp.credits, reply === 'rez' ? 29 : 30)
  }
})

test('A Runner can decline the pass-ice ability without moving, swapping, or milling', () => {
  for (const id of ['pichacao', 'copycat', 'inversificator', 'persephone']) {
    const g = fixture(), ice = rez(g, id === 'inversificator' ? 'quandary' : 'cobra')
    const p = put(g, id), other = rez(g, ice.id, 'rd'), r = run(g, ice)
    r.lastEncountered = ice.marks
    for (const s of r.subs) {
      if (id === 'inversificator') { s.broken = true; s.by = p }
      else s.fired = true
    }
    const no = decision(p, id === 'inversificator' ? /Decline/ : false)
    play(g.emit('passIce', ice), no.answer)
    no.check()
    assert.equal(r.server, 'hq')
    assert.equal(ice.server, 'hq')
    assert.equal(other.server, 'rd')
    assert.equal(p.zone, 'installed')
    assert.equal(g.runner.clicks, 4)
    assert.equal(g.runner.deck.length, 8)
    assert.equal(g.corp.deck.length, 8)
  }
})

test('Equivocation may decline to reveal, reveal and leave, or reveal and force a draw', () => {
  for (const answer of ['decline', 'leave', 'draw']) {
    const g = fixture(), p = put(g, 'equivocation'), card = g.corp.deck[0]
    let choices = 0
    play(g.makeRun('rd'), d => {
      if (d.focus !== p) return next(d)
      const yes = ++choices === 1 ? answer !== 'decline' : answer === 'draw'
      return d.options.findIndex(o => o.answer === yes)
    })
    assert.equal(choices, answer === 'decline' ? 1 : 2)
    assert.equal(card.zone, answer === 'draw' ? 'hand' : 'deck')
    assert.equal(!!g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(card.id)), answer !== 'decline')
  }
})

test('Declining an optional replacement allows the ordinary breach', () => {
  for (const id of ['analog_dreamers', 'expert_schedule_analyzer']) {
    const g = fixture(), p = put(g, id), t = put(g, 'pad_campaign', 'new')
    const hqCard = add(g, 'hedge_fund')
    const no = decision(p, id === 'analog_dreamers' ? /Decline/ : false)
    use(g, p, 'action', no.answer)
    no.check()
    assert.equal(t.zone, 'installed')
    assert.equal(g.flags.success, 1)
    assert.equal(g.flags.accessed, 1)
    assert.ok(!g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(hqCard.id)))
  }
})

test('Optional multiaccess programs preserve counters and hosted cards when limiting a breach to one card', () => {
  for (const id of ['medium', 'nerve_agent', 'devadatta_drone', 'nyashia', 'cupellation']) {
    const g = fixture(), p = put(g, id)
    const hq = ['cupellation', 'nerve_agent'].includes(id), virus = ['medium', 'nerve_agent'].includes(id)
    for (let i = 0; i < 5; i++) add(g, 'hedge_fund')
    if (virus) p.counters.virus = 2
    if (id === 'cupellation') g.host(p, add(g, 'hedge_fund'))
    const before = p.counters.power, host = g.hosted(p)
    const no = decision(p, id === 'cupellation' ? false : virus ? /Access \+0/ : /^None$/)
    let breach: Match['run']
    play(g.makeRun(hq ? 'hq' : 'rd'), d => {
      if (d.focus === p) breach = g.run
      return no.answer(d)
    })
    no.check()
    assert.equal(breach!.accessed, 1)
    assert.equal(g.runner.credits, 30)
    assert.equal(p.counters.power, before)
    if (virus) assert.equal(p.counters.virus, 3)
    assert.deepEqual(g.hosted(p), host)
  }
})

test('Declining a program interrupt allows the original damage, trash, or trace to resolve', () => {
  for (const id of ['deus_x', 'net_shield', 'llds_energy_regulator', 'disrupter']) {
    const g = fixture(), p = put(g, id), card = add(g, 'sure_gamble')
    const no = decision(p, ['deus_x', 'llds_energy_regulator'].includes(id) ? /Decline/ : false)
    if (id === 'llds_energy_regulator') {
      const hw = put(g, 'box_e')
      play(g.trashMany([hw], 'corp'), no.answer)
      assert.equal(hw.zone, 'discard')
    } else if (id === 'disrupter') {
      const ice = rez(g, 'hunter')
      run(g, ice)
      play(g.fireSub(ice, g.subs(ice)[0]), no.answer)
      assert.equal(g.runner.tags, 1)
    } else {
      play(g.damage(1, 'net'), no.answer)
      assert.equal(card.zone, 'discard')
    }
    no.check()
    assert.equal(p.zone, 'installed')
    assert.equal(g.runner.credits, 30)
  }
})

test('A declaration of zero and a declined search still pay the action’s fixed costs', () => {
  for (const id of ['misdirection', 'djinn']) {
    const g = fixture(), p = put(g, id), virus = add(g, 'medium', 'deck')
    g.runner.tags = 2
    const no = decision(p, id === 'misdirection' ? /^0₡/ : /Shuffle only/)
    use(g, p, 'action', no.answer)
    no.check()
    assert.equal(g.runner.clicks, id === 'misdirection' ? 2 : 3)
    assert.equal(g.runner.credits, id === 'misdirection' ? 30 : 29)
    assert.equal(g.runner.tags, 2)
    assert.equal(virus.zone, 'deck')
    assert.equal(g.runner.hand.length, 0)
  }
})

test('Bug can ignore the first draw and pay to reveal the next', () => {
  const g = fixture()
  g.flags['success:hq'] = 1
  const p = put(g, 'bug')
  for (const accept of [false, true]) {
    const choice = decision(p, accept)
    const card = g.corp.deck[0]
    play(g.draw('corp', 1), choice.answer)
    choice.check()
    assert.equal(card.zone, 'hand')
    assert.equal(g.runner.credits, accept ? 28 : 30)
    assert.equal(!!g.project('runner').events?.some(e => e.kind === 'reveal' && e.ids?.includes(card.id)), accept)
  }
})

test('Crypsis can be trashed even with a virus available', () => {
  const g = fixture(), p = put(g, 'crypsis')
  rez(g, 'ice_wall')
  use(g, p)
  const trash = decision(p, /Trash Crypsis/)
  play(g.makeRun('hq'), d => d.focus === p ? trash.answer(d) : dynamic(d))
  trash.check()
  assert.equal(p.zone, 'discard')
  assert.equal(g.flags.success, 1)
})

test('Snitch can leave an outer ice concealed and expose the next one', () => {
  const g = fixture(), inner = put(g, 'quandary', 'hq'), outer = put(g, 'ice_wall', 'hq')
  const p = put(g, 'snitch')
  let asked = 0
  play(g.makeRun('hq'), d => {
    if (d.focus !== p) return next(d)
    const yes = ++asked > 1
    return d.options.findIndex(o => o.answer === yes)
  })
  assert.ok(asked > 1)
  assert.equal(g.flags['exposedBy:' + inner.uid], g.serial)
  assert.ok(!g.flags['exposedBy:' + outer.uid])
  assert.ok(!g.flags.success)
})

test('Declining an optional subtype preserves the once-per-turn use for a later encounter', () => {
  for (const [id, type] of [['engolo', 'code gate'], ['laamb', 'barrier'], ['panchatantra', 'next']]) {
    const g = fixture(), ice = rez(g, 'cobra'), p = put(g, id)
    for (let i = 0; i < 3; i++) {
      run(g, ice).phase = 'encounter-ice'
      const choice = decision(p, id === 'panchatantra' ? i === 0 ? /^Decline$/ : /^NEXT$/ : i > 0)
      play(g.emit('encounter', ice), choice.answer)
      choice.check(i === 2 ? 0 : 1)
      assert.equal(g.subtype(ice, type), i === 1)
      assert.equal(g.runner.credits, i > 0 && id !== 'panchatantra' ? 28 : 30)
    }
  }
})

test('Wari can decline, expose a miss, or return the ice matching any of the three named types', () => {
  for (const [defense, type, result] of [
    ['ice_wall', '', 'decline'], ['ice_wall', 'sentry', 'miss'],
    ['ice_wall', 'barrier', 'match'], ['cobra', 'sentry', 'match'], ['quandary', 'code gate', 'match'],
  ]) {
    const g = fixture(), p = put(g, 'wari'), ice = put(g, defense, 'rd')
    const start = decision(p, !!type), name = decision(p, new RegExp('^' + type + '$', 'i'))
    play(g.makeRun('hq'), d => label(d, /^Sentry$/i) >= 0 ? name.answer(d) : start.answer(d))
    start.check()
    name.check(type ? 1 : 0)
    assert.equal(p.zone, type ? 'discard' : 'installed')
    assert.equal(ice.zone, result === 'match' ? 'hand' : 'installed')
    if (result === 'miss') assert.equal(g.flags['exposedBy:' + ice.uid], g.serial)
    if (!type) assert.ok(!g.flags['exposedBy:' + ice.uid])
  }
})

test('Independent Umbrella choices let either, both, or neither player draw', () => {
  for (const active of ['runner', 'corp'] as const) for (const drawR of [false, true]) for (const drawC of [false, true]) {
    const g = fixture(), ice = rez(g, 'quandary'), p = put(g, 'umbrella')
    put(g, 'botulus')
    g.active = active
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    const asked: string[] = []
    play(g.breakSubs(p, 3, true), d => {
      if (d.focus !== p) return next(d)
      asked.push(d.side)
      return d.options.findIndex(o => o.answer === (d.side === 'runner' ? drawR : drawC))
    })
    assert.deepEqual(asked, active === 'runner' ? ['runner', 'corp'] : ['corp', 'runner'])
    assert.ok(r.subs[0].broken)
    assert.equal(g.runner.hand.length, Number(drawR))
    assert.equal(g.corp.hand.length, Number(drawC))
  }
})

test('Optional exchanges, charges and full-break counters can be declined without spending a card', () => {
  for (const id of ['abaasy', 'flux_capacitor', 'orca', 'takobi']) {
    const g = fixture(), ice = rez(g, id === 'orca' ? 'cobra' : 'quandary')
    const p = put(g, id), t = put(g, 'poison_vial'), card = add(g, 'sure_gamble')
    const breaker = ['abaasy', 'orca'].includes(id) ? p : put(g, 'gordian_blade')
    const r = run(g, ice), n = t.counters.power
    r.phase = 'encounter-ice'
    const no = decision(p, id === 'takobi' ? false : /Decline/)
    play(g.breakSubs(breaker, 3, true), no.answer)
    no.check()
    assert.ok(r.subs.every(s => s.broken))
    assert.equal(t.counters.power, n)
    assert.ok(!p.counters.power)
    assert.equal(g.runner.deck.length, 8)
    assert.equal(card.zone, 'hand')
  }
})

test('Successful runs can leave existing installations and counters unchanged', () => {
  for (const id of ['nga', 'world_tree', 'cordyceps', 'conduit']) {
    const g = fixture(), p = put(g, id), other = put(g, 'docklands_pass')
    const a = put(g, 'quandary', 'rd'), b = put(g, 'ice_wall', 'hq')
    const no = decision(p, id === 'cordyceps' ? /Keep counter/ : id === 'world_tree' ? /Keep your cards/ : false)
    play(g.makeRun('rd'), no.answer)
    no.check()
    assert.equal(other.zone, 'installed')
    assert.equal(g.corp.deck.length, 8)
    assert.equal(g.corp.discard.length, 0)
    assert.equal(p.counters.virus || 0, id === 'cordyceps' ? 2 : 0)
    assert.equal(p.counters.power || 0, id === 'nga' ? 3 : 0)
    assert.deepEqual([a.server, b.server], ['rd', 'hq'])
  }
})

test('Each elective ice subtype lasts exactly as long as its granting program specifies', () => {
  for (const id of ['pelangi', 'panchatantra']) {
    const g = fixture(), p = put(g, id), a = rez(g, 'ice_wall'), b = rez(g, 'quandary')
    const pelangi = id === 'pelangi'
    const types = pelangi ? cardPool(g).iceSubtypes :
      cardPool(g).subtypes.filter(t => !['barrier', 'code gate', 'sentry'].includes(t))
    for (const type of types) {
      const ice = type === 'barrier' ? b : a
      const r = run(g, ice)
      r.phase = 'encounter-ice'
      const choose = (d: Decision) => d.options.findIndex(o => o[choiceValue] === type)
      if (pelangi) {
        p.counters.virus = 1
        use(g, p, r.phase, choose)
        assert.equal(p.counters.virus, 0)
      } else play(g.emit('encounter', ice), choose)
      assert.ok(g.subtype(ice, type), type)
      r.boosts = {}
      assert.equal(g.subtype(ice, type), !pelangi, type)
      run(g, ice)
      assert.equal(g.subtype(ice, type), false, type)
      g.serial++
    }
  }
})

test('Chameleon and Paintbrush can agree on any primary subtype to break a mythic ice', () => {
  for (const type of ['barrier', 'code gate', 'sentry']) {
    const g = fixture(), ice = rez(g, 'mother_goddess')
    const choose = (d: Decision) => d.options.findIndex(o => o.card === ice.uid || o.label.toLowerCase() === type)
    const p = put(g, 'chameleon', undefined, choose), tool = put(g, 'paintbrush')
    put(g, 'k2cp_turbine')
    use(g, tool, 'action', choose)
    assert.ok(g.subtype(ice, type))
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    const a = cardAbilities(g, 'runner', { phase: r.phase }).find(o => o.card === p.uid && o.breakCount)
    assert.ok(a?.exec)
    play(a.exec())
    assert.ok(r.subs[0].broken)
  }
})

test('Server-specific programs target only the selected central server', () => {
  for (const server of ['hq', 'rd', 'archives']) {
    const pick = (d: Decision) => d.options.findIndex(o => o.server === server || o[choiceValue] === server)
    {
      const g = fixture(), p = put(g, 'plague', undefined, pick)
      for (const target of ['hq', 'rd', 'archives']) {
        const before = p.counters.virus || 0
        play(g.makeRun(target))
        assert.equal(p.counters.virus || 0, before + (server === target ? 2 : 0))
      }
    }
    {
      const g = fixture(), p = put(g, 'tracker')
      rez(g, 'ice_wall', server)
      play(g.emit('turnStart'), pick)
      use(g, p)
      assert.equal(g.flags['success:' + server], 1)
      assert.equal(g.runner.credits, 28)
    }
    {
      const g = fixture(), p = put(g, 'cyber_cypher', undefined, pick)
      put(g, 'diwan', undefined, pick)
      for (const target of ['hq', 'rd', 'archives']) {
        const ice = add(g, 'quandary'), cost = server === target ? 1 : 0
        const before = g.corp.credits
        play(g.install(ice, target))
        assert.equal(g.corp.credits, before - cost)
        play(g.rez(ice, Infinity))
        play(g.makeRun(target), dynamic)
        assert.equal(g.flags['success:' + target] || 0, cost)
        assert.equal(p.zone, 'installed')
      }
    }
  }
})

test('Atman can start at zero. Puffer can accept another power counter instead of shedding one', () => {
  const g = fixture(), p = put(g, 'atman', undefined, d => label(d, /^0/)), q = put(g, 'puffer')
  assert.equal(g.strength(p), 0)
  assert.equal(g.runner.credits, 30)
  use(g, q)
  const again = decision(q, /^\+1 power/)
  use(g, q, 'action', again.answer)
  again.check()
  assert.equal(g.strength(q), 4)
  assert.equal(g.memory(), 4)
  assert.equal(g.runner.clicks, 2)
})

test('A private search may fail to find a legal card even if one is in the stack', () => {
  for (const id of ['self_modifying_code', 'world_tree', 'muse', 'customized_secretary']) {
    const g = fixture(), card = add(g, 'corroder', 'deck')
    g.runner.deck = [card, ...g.runner.deck.filter(t => t !== card)]
    const original = put(g, 'leech'), p = add(g, id)
    const skip = decision(p, /^Shuffle only$|^Decline$|^Done$/)
    play(g.install(p, undefined, Infinity), skip.answer)
    if (id === 'world_tree') play(g.makeRun('rd'), d => {
      const i = d.focus === p ? d.options.findIndex(o => o.card === original.uid) : -1
      return i >= 0 ? i : skip.answer(d)
    })
    if (id === 'self_modifying_code') use(g, p, 'action', skip.answer)
    skip.check()
    assert.equal(card.zone, 'deck')
    assert.equal(g.hosted(p).length, 0)
    assert.equal(g.runner.credits, id === 'self_modifying_code' ? 28 : 30)
    assert.equal(p.zone, id === 'self_modifying_code' ? 'discard' : 'installed')
    assert.equal(original.zone, id === 'world_tree' ? 'discard' : 'installed')
  }
})

test('Muse installs a grip program on itself or a grip Trojan directly on the ice', () => {
  for (const id of ['botulus', 'unity']) {
    const g = fixture(), ice = rez(g, 'ice_wall'), card = add(g, id)
    const host = put(g, 'muse', undefined, d => {
      const i = label(d, /^Grip$/)
      return i < 0 ? next(d) : i
    })
    assert.equal(card.zone, 'installed')
    assert.equal(card.host, id === 'botulus' ? ice : host)
    assert.equal(g.runner.credits, 30 - card.card.cost!)
  }
})

test('Heliamphora may conserve its replacement for a later Archives access, then resumes normal accesses', () => {
  const g = fixture(), p = put(g, 'heliamphora')
  const r = run(g, undefined, 'archives')
  r.flags['breaching:archives'] = g.flags['breach:archives'] = 1
  const first = add(g, 'hedge_fund', 'discard'), second = add(g, 'ice_wall', 'discard')
  const last = add(g, 'offworld_office', 'discard')
  const decline = decision(p, false), host = decision(p, true)
  play(g.access(first), decline.answer)
  decline.check()
  assert.equal(first.zone, 'discard')
  play(g.access(second), host.answer)
  play(g.access(last), host.answer)
  host.check()
  assert.deepEqual(g.hosted(p), [second])
  assert.equal(g.runner.points, 2)
})

test('Consume may leave one trashed Corp card uncounted and charge on the next', () => {
  const g = fixture(), p = put(g, 'consume')
  for (const yes of [false, true]) {
    const source = add(g, 'ice_wall'), choice = decision(p, yes)
    play(g.trashMany([source], 'runner'), choice.answer)
    choice.check()
    assert.equal(source.zone, 'discard')
    assert.equal(p.counters.virus || 0, Number(yes))
  }
})

test('Sipa may leave outermost ice in place but cannot swap after a second full break that turn', () => {
  const g = fixture(), p = put(g, 'sipa')
  const first = rez(g, 'ice_wall'), second = rez(g, 'ice_wall', 'rd')
  put(g, 'corroder')
  const no = decision(p, /Decline/)
  for (const server of ['hq', 'rd']) {
    play(g.makeRun(server), d => d.focus === p ? no.answer(d) : dynamic(d))
    no.check()
    assert.equal(g.flags['success:' + server], 1)
    assert.deepEqual([first.server, second.server], ['hq', 'rd'])
  }
})

test('A paused manual Savant choice preserves the original batch requirement after recovery', () => {
  for (const old of [true, false]) {
    const base = findPuzzle('pressure-test')!
    const puzzle = {
      ...base, clicks: 3, runner: { ...base.runner, credits: 12 },
      rig: ['savant', 'box_e', 'k2cp_turbine'],
      servers: [{ id: 'hq', ice: ['fairchild_3_0'], root: [] }],
    }
    const { corp, runner } = puzzleDecks(puzzle)
    const g = new Match('savant-pairs', corp, runner, undefined, puzzle)
    if (old) Object.assign(g, { cardPoolVersion: 5 })
    const actions = () => g.project('runner').actions
    g.apply('runner', actions().find(a => a.kind === 'run' && a.server === 'hq')!.key)
    const manual = actions().find(a => a.id === 'savant' && a.breakCount)
    assert.ok(manual)
    g.apply('runner', manual.key)
    g.apply('runner', actions().find(a => a.subIndex === 1)!.key)
    const back = reopen(g)
    assert.deepEqual(back.menu(), g.menu())
    const done = actions().find(a => a.mode === 'done')
    assert.equal(!!done, old)
    back.apply('runner', (done ?? actions().find(a => a.subIndex === 2)!).key)
    assert.deepEqual(back.run!.subs.map(s => s.broken), [false, true, !old])
    assert.equal(back.runner.credits, 10)
  }
})

test('Surfer follows the encountered barrier inward or outward, changing how many encounters remain', () => {
  for (const outward of [false, true]) {
    const g = fixture(), inner = rez(g, 'ice_wall'), middle = rez(g, 'ice_wall'), outer = rez(g, 'ice_wall')
    const surfer = put(g, 'surfer')
    put(g, 'corroder')
    let moved = false
    play(g.makeRun('hq'), d => {
      if (d.focus === surfer) return d.options.findIndex(o => o.card === (outward ? outer : inner).uid)
      if (g.run?.ice === middle && !moved) {
        const i = d.options.findIndex(o => o.card === surfer.uid)
        if (i >= 0) { moved = true; return i }
      }
      return dynamic(d)
    })
    const order = g.servers.find(s => s.id === 'hq')!.ice
    assert.equal(order[outward ? 2 : 0], middle)
    assert.equal(g.flags.success, 1)
    // 2 credits to swap, then one per encounter, including the outer wall.
    assert.equal(g.runner.credits, outward ? 24 : 26)
  }
})

test('Paperclip gains strength even if X falls short and breaks only after reaching the barrier', () => {
  for (const x of [1, 2]) {
    const g = fixture(), ice = rez(g, 'wall_of_static'), p = put(g, 'paperclip')
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    use(g, p, r.phase, d => {
      const price = d.options.findIndex(o => (o.mode ?? o[choiceValue]) === x)
      return price < 0 ? next(d) : price
    })
    assert.equal(g.strength(p), 1 + x)
    assert.equal(g.runner.credits, 30 - x)
    assert.equal(r.subs[0].broken, x === 2)
  }
})

test('An innermost Pawn may promote a different piece from either grip or heap', () => {
  for (const fromGrip of [false, true]) {
    const g = fixture(), ice = put(g, 'ice_wall', 'rd'), pawn = put(g, 'pawn')
    use(g, pawn)
    assert.equal(pawn.host, ice)
    const grip = add(g, 'knight'), heap = add(g, 'rook', 'discard')
    play(g.makeRun('hq'), d => {
      const i = d.options.findIndex(o => o.card === (fromGrip ? grip : heap).uid)
      return i < 0 ? next(d) : i
    })
    assert.equal(pawn.zone, 'discard')
    assert.equal(grip.zone, fromGrip ? 'installed' : 'hand')
    assert.equal(heap.zone, fromGrip ? 'discard' : 'installed')
    assert.equal(g.runner.credits, 30)
  }
})

test('A self-trashed Endless Hunger still breaks the end-the-run instruction', () => {
  for (const self of [false, true]) {
    const g = fixture(), ice = rez(g, 'enigma'), p = put(g, 'endless_hunger'), other = put(g, 'daily_casts')
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    use(g, p, r.phase, d => d.options.findIndex(o => o.card === (self ? p : other).uid))
    assert.deepEqual(r.subs.map(row => row.broken), [false, true])
    assert.equal(r.subs[1].by, p)
    assert.equal(p.zone, self ? 'discard' : 'installed')
    assert.equal(other.zone, self ? 'installed' : 'discard')
  }
})

test('Musaazi and Yusuf pay a counter from the chosen source for either strength or a break', () => {
  for (const self of [false, true]) for (const id of ['musaazi', 'yusuf']) {
    const g = fixture(), ice = rez(g, id === 'musaazi' ? 'rototurret' : 'ice_wall')
    const p = put(g, id), cache = put(g, 'cache'), strength = g.strength(p)
    p.counters.virus = 3
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    for (const breaking of [false, true]) {
      const a = options(g, p, r.phase).find(o => !!o.breakCount === breaking)
      assert.ok(a?.exec)
      play(a.exec(), d => {
        const i = d.options.findIndex(o => o.card === (self ? p : cache).uid)
        return i < 0 ? next(d) : i
      })
      const left = breaking ? 1 : 2
      assert.equal(p.counters.virus, self ? left : 3)
      assert.equal(cache.counters.virus, self ? 3 : left)
      assert.equal(g.strength(p), strength + 1)
      assert.equal(r.subs[0].broken, breaking)
    }
  }
})

test('Wari returns only an exposed match when facedown targets have different subtypes', () => {
  for (const match of [false, true]) {
    const g = fixture(), wall = put(g, 'ice_wall', 'rd'), decoy = put(g, 'quandary', 'rd')
    const p = put(g, 'wari'), target = match ? wall : decoy
    play(g.makeRun('hq'), d => {
      const i = d.options.findIndex(o => d.focus === p && (o.label === 'Barrier' || o.card === target.uid))
      return i < 0 ? next(d) : i
    })
    assert.equal(wall.zone, match ? 'hand' : 'installed')
    assert.equal(decoy.zone, 'installed')
    assert.equal(p.zone, 'discard')
    if (!match) assert.equal(g.flags['exposedBy:' + decoy.uid], g.serial)
  }
})
