import { baseDesign } from '../../reboot.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { cardAbilities, windowAbilities } from '../../engine/actions.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { canBreak } from '../../engine/breakPlan.ts'
import { add, fixture, label, next, play, put, rez, run } from '../rulings/rigCases.ts'

const printed = Object.values(cards).filter(c => c.type === 'program' && c.subtypes.includes('icebreaker'))

// Vary subtype, strength and subroutine count independently. Five rows let
// even "up to 3" be distinguished from "any number" in a single activation.
function encounter(id: string, type = 'barrier', n = 5) {
  const g = fixture(), ice = rez(g, 'wall_of_static')
  ice.card = { ...ice.card, subtypes: [type], strength: 0, cost: 5 }
  if (id === 'begemot') add(g, 'sure_gamble')
  const p = put(g, id, undefined, d => {
    const choice = label(d, /^HQ$/)
    return choice >= 0 ? choice : next(d)
  })
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  r.subs = Array.from({ length: n }, () => new EncounterRow(g.subs(ice)[0]))
  const menu = () => cardAbilities(g, 'runner', { phase: r.phase }).filter(o => o.card === p.uid)
  const broken = () => r.subs.filter(s => s.by === p && s.broken).length
  return { g, p, ice, r, menu, broken }
}

for (const c of printed) {
  const line = c.text.split('\n').find(line => /^\d+\[credit\]: \+\d+ strength/.test(line) &&
    !/stealth|if this program can interface/i.test(line))
  if (!line) continue
  test(c.title + ' gains its printed strength for the stated fee and duration', () => {
    const [cost, amount] = line.match(/\d+/g)!.map(Number)
    const { g, p, r, menu } = encounter(c.id)
    const before = g.strength(p)
    g.runner.credits = cost - 1
    assert.ok(!menu().some(o => o.dynamic === 'pump'), c.id)
    g.runner.credits = cost
    const boost = menu().find(o => o.dynamic === 'pump')
    assert.ok(boost?.exec, c.id)
    play(boost.exec())
    assert.equal(g.runner.credits, 0, c.id)
    assert.equal(g.strength(p), before + amount, c.id)
    r.boosts = {}
    assert.equal(g.strength(p), before + (line.includes('remainder of this run') ? amount : 0), c.id)
  })
}

for (const c of printed) for (const line of c.text.split('\n')) {
  const m = /^Interface → (\d+)\[credit\]: Break (?:up to )?(\d+|any number of) (?:(sentry|barrier|code gate|tracer) )?subroutines?/i.exec(line)
  if (!m || /stealth|virtual resources/.test(line)) continue
  test(c.title + ' enforces strength, subtype and single-activation price for ' + line, () => {
    const price = Number(m[1]), batch = Number(m[2]) || 5
    const design = baseDesign(c.id)
    const subtype = m[3] || (design === 'ika' || design === 'living_mural' ? 'sentry' : '')
    const { g, p, ice, menu, broken } = encounter(c.id, subtype || 'barrier', design === 'vamadeva' ? 1 : 5)
    if (design === 'tunnel_vision') g.flags['mark:hq'] = 1
    if (design === 'ika' || design === 'knight') g.rehost(ice, p)
    if (design === 'sadyojata') ice.card.subtypes.push('sentry', 'code gate')
    if (design === 'umbrella') put(g, 'botulus')
    if (c.subtypes.includes('klesha')) ice.counters.virus = 1
    const select = () => menu().find(o => o.breakCount && (o.creditCost ?? 0) === price)
    ice.card.strength = g.strength(p) + 1
    assert.ok(!select(), c.id)
    ice.card.strength = design === 'wyrm' ? 0 : g.strength(p)
    if (subtype) {
      ice.card.subtypes = ['mythic']
      assert.ok(!select(), c.id)
      ice.card.subtypes = [subtype]
    }
    if (price) {
      g.runner.credits = price - 1
      assert.ok(!select(), c.id)
    }
    g.runner.credits = price
    const activation = select()
    assert.ok(activation?.exec, c.id)
    play(activation.exec(), () => 0)
    assert.equal(broken(), batch, c.id)
    assert.equal(g.runner.credits, 0, c.id)
  })
}

test('Panchatantra can give Sadyojata its third distinct subtype even if no ice has it printed', () => {
  for (const [type, breaks] of [['NEXT', false], ['Bioroid', true]] as const) {
    const g = fixture(), ice = rez(g, 'next_bronze')
    put(g, 'panchatantra')
    const p = put(g, 'sadyojata')
    play(g.makeRun('hq'), d => {
      const i = d.options.findIndex(o => o.label.toLowerCase() === type.toLowerCase() || o.card === p.uid && o.breakCount)
      return i >= 0 ? i : next(d)
    })
    assert.equal(Boolean(g.flags.success), breaks)
    assert.equal(g.runner.credits, breaks ? 29 : 30)
    assert.equal(g.subtype(ice, 'bioroid'), false)
  }
})

test('Self-trash interfaces still break their paid batch after the program leaves play', () => {
  for (const [id, type, count] of [
    ['crowbar', 'code gate', 3], ['spike', 'barrier', 3], ['shiv', 'sentry', 3],
    ['sharpshooter', 'destroyer', 5], ['deus_x', 'ap', 5], ['revolver', 'sentry', 1],
  ] as const) {
    const { p, g, menu, broken } = encounter(id, type)
    if (id === 'revolver') p.counters.power = 0
    const ability = menu().find(o => o.breakCount)
    assert.ok(ability?.exec, id)
    play(ability.exec(), () => 0)
    assert.equal(p.zone, 'discard', id)
    assert.equal(broken(), count, id)
    assert.equal(g.runner.credits, 30, id)
  }
})

test('A counter interface spends one counter per batch and stops when empty', () => {
  for (const [id, type, counter, count, loaded] of [
    ['cerberus_cuj_0_h3', 'sentry', 'power', 2, 4], ['cerberus_lady_h1', 'barrier', 'power', 2, 4],
    ['cerberus_rex_h2', 'code gate', 'power', 2, 4], ['overmind', 'barrier', 'power', 1, 3],
    ['mammon', 'mythic', 'power', 1, 0], ['god_of_war', 'mythic', 'virus', 1, 0],
    ['audrey_v2', 'mythic', 'virus', 2, 0], ['yusuf', 'barrier', 'virus', 1, 0],
    ['musaazi', 'sentry', 'virus', 1, 0],
  ] as const) {
    const { p, g, menu, broken } = encounter(id, type)
    assert.equal(p.counters[counter] ?? 0, loaded, id)
    p.counters[counter] = 1
    const ability = menu().find(o => o.breakCount)
    assert.ok(ability?.exec, id)
    play(ability.exec(), () => 0)
    assert.equal(broken(), count, id)
    assert.equal(p.counters[counter], 0, id)
    assert.equal(g.runner.credits, 30, id)
    assert.ok(!menu().some(o => o.breakCount), id)
  }
})

test('Dedicated stealth abilities cannot use pool credits and spend their exact stealth cost', () => {
  for (const [id, type, amount] of [
    ['dagger', 'sentry', 5], ['switchblade', 'sentry', 7], ['afterimage', 'sentry', 2],
    ['refractor', 'code gate', 3], ['penrose', 'code gate', 3],
  ] as const) {
    const { g, p, menu } = encounter(id, type)
    const start = g.strength(p)
    assert.ok(!menu().some(a => a.dynamic === 'pump'), id)
    const s = put(g, 'cloak')
    const pump = menu().find(a => a.dynamic === 'pump')
    assert.ok(pump?.exec, id)
    play(pump.exec())
    assert.equal(g.strength(p), start + amount, id)
    assert.equal(s.counters.credit, 0, id)
    assert.equal(g.runner.credits, 30, id)
  }
  for (const [id, type, cost] of [['dai_v', 'mythic', 2], ['switchblade', 'sentry', 1]] as const) {
    const { g, menu, broken } = encounter(id, type)
    const s = put(g, 'penumbral_toolkit')
    s.counters.credit = cost - 1
    assert.ok(!menu().some(a => a.breakCount), id)
    s.counters.credit++
    const a = menu().find(a => a.breakCount)
    assert.ok(a?.exec, id)
    play(a.exec(), () => 0)
    assert.equal(broken(), 5, id)
    assert.equal(s.counters.credit ?? 0, 0, id)
    assert.equal(g.runner.credits, 30, id)
  }
})

test('Adept, Sage and Savant convert free memory into strength and pay for the correct subtype batch', () => {
  for (const [id, subtype, base, batch] of [
    ['adept', 'sentry', 2, 1], ['adept', 'barrier', 2, 1],
    ['sage', 'code gate', 0, 1], ['sage', 'barrier', 0, 1],
    ['savant', 'code gate', 1, 2], ['savant', 'sentry', 1, 1],
  ] as const) {
    const { g, p, menu, broken } = encounter(id, subtype)
    assert.equal(g.strength(p), base + 2, id)
    put(g, 'magnum_opus')
    assert.equal(g.strength(p), base, id)
    const a = menu().find(a => a.breakCount)
    assert.ok(a?.exec, id)
    play(a.exec(), () => 0)
    assert.equal(broken(), batch, id)
    assert.equal(g.runner.credits, 28, id)
  }
})

test('Automatic payments reserve stealth for programs with a use for it, even during a different activation', () => {
  for (const id of [
    'afterimage', 'baker', 'corsair', 'lampades', 'penrose', 'mu_safecracker', 'blackat', 'blackstone',
    'dagger', 'dai_v', 'fawkes', 'houdini', 'refractor', 'switchblade',
  ]) {
    const { g, menu } = encounter('corroder')
    put(g, id)
    const cloak = put(g, 'cloak')
    play(menu().find(o => o.dynamic === 'pump')!.exec!(), d => {
      const offer = d.funding?.sources.find(a => a.kind === 'card')
      return offer ? d.options.findIndex(o => o.mode === offer.suggested) : next(d)
    })
    assert.equal(cloak.counters.credit, 1, id)
    assert.equal(g.runner.credits, 29, id)
  }
})

test('Selective counter plans spend one counter per activation, including a partially used last batch', () => {
  for (const [id, type, counter, batch] of [
    ['cerberus_cuj_0_h3', 'sentry', 'power', 2], ['cerberus_lady_h1', 'barrier', 'power', 2],
    ['cerberus_rex_h2', 'code gate', 'power', 2], ['overmind', 'barrier', 'power', 1],
    ['mammon', 'mythic', 'power', 1], ['god_of_war', 'mythic', 'virus', 1],
    ['audrey_v2', 'mythic', 'virus', 2], ['botulus', 'barrier', 'virus', 1],
  ] as const) {
    const { p, r, menu } = encounter(id, type)
    p.counters[counter] = 3
    const a = menu().find(o => o.breakQuote && o.breakQuote.max >= 3)
    assert.ok(a?.breakSelected, id)
    play(a.breakSelected([1, 2, 4]))
    assert.deepEqual(r.subs.map(s => s.broken), [false, true, true, false, true], id)
    assert.equal(p.counters[counter], batch === 2 ? 1 : 0, id)
  }
})

test('Selective plans can repeat a secondary printed interface for its own subtype and price', () => {
  for (const [id, type, price] of [
    ['adept', 'barrier', 2], ['sage', 'barrier', 2], ['savant', 'sentry', 2], ['penrose', 'barrier', 1],
  ] as const) {
    const { g, r, menu } = encounter(id, type)
    const a = menu().find(o => o.breakQuote && o.breakQuote.max >= 3)
    assert.ok(a?.breakSelected, id)
    play(a.breakSelected([0, 2, 4]))
    assert.deepEqual(r.subs.map(s => s.broken), [true, false, true, false, true], id)
    assert.equal(g.runner.credits, 30 - 3 * price, id)
  }
})

test('Cloud memory exemption switches on and off at two link for every printed cloud breaker', () => {
  for (const c of printed.filter(c => c.text.includes('at least 2[link]'))) {
    const g = fixture()
    put(g, c.id)
    assert.equal(g.memory(), 1, c.id)
    put(g, 'access_to_globalsec')
    assert.equal(g.memory(), 1, c.id)
    const second = put(g, 'access_to_globalsec')
    assert.equal(g.memory(), 0, c.id)
    play(g.trash(second))
    assert.equal(g.memory(), 1, c.id)
  }
})

test('Maven counts all installed programs while Echelon and the disposable cloud breakers count only icebreakers', () => {
  for (const id of ['maven', 'echelon', 'crowbar', 'shiv', 'spike']) {
    const g = fixture(), p = put(g, id)
    assert.equal(g.strength(p), 1, id)
    const breaker = put(g, 'corroder')
    put(g, 'fermenter')
    assert.equal(g.strength(p), id === 'maven' ? 3 : 2, id)
    play(g.trash(breaker))
    assert.equal(g.strength(p), id === 'maven' ? 2 : 1, id)
  }
})

test('The returning breakers pay two to derez only after they have fully broken the target', () => {
  for (const [id, type] of [['golden', 'sentry'], ['peregrine', 'code gate'], ['saker', 'barrier']]) {
    const { g, p, ice, menu } = encounter(id, type, 2)
    const bounce = () => menu().find(o => !o.dynamic && !o.breakCount)
    play(menu().find(o => o.breakSelected)!.breakSelected!([0]))
    assert.ok(!bounce())
    play(menu().find(o => o.breakCount)!.exec!())
    assert.ok(bounce())
    play(bounce()!.exec!())
    assert.equal(p.zone, 'hand')
    assert.ok(!ice.rezzed)
    assert.equal(g.runner.credits, id === 'golden' ? 24 : 26)
  }
})

test('Musaazi and Yusuf may gain a counter after success and spend a counter from another virus to boost', () => {
  for (const id of ['musaazi', 'yusuf']) {
    const g = fixture(), p = put(g, id), bank = put(g, 'cache')
    play(g.makeRun('archives'))
    assert.equal(p.counters.virus, 1)
    const ice = rez(g, 'ice_wall')
    run(g, ice).phase = 'encounter-ice'
    const pump = cardAbilities(g, 'runner', { phase: 'encounter-ice' })
      .find(o => o.card === p.uid && !o.breakCount)
    assert.ok(pump?.exec)
    play(pump.exec(), d => d.options.findIndex(o => o.card === bank.uid))
    assert.equal(bank.counters.virus, 2)
    assert.equal(p.counters.virus, 1)
    assert.equal(g.strength(p), id === 'musaazi' ? 2 : 4)
  }
})

test('Three virtual resources unlock Utae’s repeatable interface without consuming its once-per-run batch', () => {
  const { g, menu, broken } = encounter('utae', 'code gate')
  for (const id of ['amelia_earhart', 'trickster_taka']) put(g, id)
  const one = () => menu().find(o => o.abilityMode === 'virtual')
  assert.ok(!one())
  put(g, 'fencer_fueno')
  for (let i = 0; i < 2; i++) {
    assert.ok(one())
    play(one()!.exec!())
  }
  assert.equal(broken(), 2)
  assert.equal(g.runner.credits, 28)
  const pair = menu().find(o => o.abilityMode === 'paid' && o.breakCount === 2)
  assert.ok(pair?.exec)
  play(pair.exec(), () => 0)
  assert.equal(broken(), 4)
  assert.equal(g.runner.credits, 26)
  assert.ok(!menu().some(o => o.abilityMode === 'paid'))
  assert.ok(one())
})

test('GameDragon Pro retains strength bought between encounters with variable or stealth costs', () => {
  for (const [id, price, stealth, boost] of [
    ['blackat', 2, 0, 1], ['blackat', 1, 1, 2], ['switchblade', 0, 1, 7],
  ] as const) {
    const g = fixture(), p = put(g, id), ice = rez(g, 'ice_wall')
    assert.equal(put(g, 'gamedragon_pro').host, p)
    const card = add(g, 'sure_gamble'), cloak = stealth ? put(g, 'cloak') : undefined
    g.runner.credits = price
    const r = run(g, ice)
    r.phase = 'movement'
    const before = g.strength(p)
    const offers = windowAbilities(g, 'runner', 'movement').filter(o => o.card === p.uid && o.dynamic === 'pump')
    assert.equal(offers.length, 1, id)
    play(offers[0].exec!())
    assert.equal(g.runner.credits, 0, id)
    if (cloak) assert.equal(cloak.counters.credit, 0, id)
    assert.equal(card.zone, 'hand', id)
    assert.ok(!r.subs[0].broken, id)
    r.boosts = {}
    r.phase = 'encounter-ice'
    assert.equal(g.strength(p), before + boost, id)
  }
})

test('Faust can discard one card to boost between encounters with System Seizure', () => {
  const g = fixture(), p = put(g, 'faust'), ice = rez(g, 'ice_wall')
  play(g.play(add(g, 'system_seizure')))
  const payment = add(g, 'sure_gamble'), keep = add(g, 'corroder'), r = run(g, ice)
  r.phase = 'movement'
  const offers = windowAbilities(g, 'runner', 'movement').filter(o => o.card === p.uid)
  assert.equal(offers.length, 1)
  play(offers[0].exec!(), d => d.options.findIndex(o => o.card === payment.uid))
  assert.deepEqual(g.runner.hand, [keep])
  assert.ok(g.runner.discard.includes(payment))
  assert.equal(g.strength(p), 4)
  assert.ok(!r.subs[0].broken)
})

test('Sadyojata counts current subtypes, including those Mother Goddess inherits from other ice', () => {
  const g = fixture(), p = put(g, 'sadyojata'), goddess = rez(g, 'mother_goddess'), ice = rez(g, 'ice_wall')
  put(g, 'panchatantra')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  play(g.emit('encounter', ice), d => label(d, /virtual/i))
  r.ice = goddess
  g.boost(p, 5)
  const canBreak = () => cardAbilities(g, 'runner', { phase: r.phase }).some(o => o.card === p.uid && o.breakCount)
  assert.ok(canBreak()) // Mythic, barrier and virtual.
  ice.rezzed = false
  assert.ok(!canBreak())
  const changeling = rez(g, 'changeling')
  changeling.counters.advancement = 1
  r.ice = changeling
  assert.ok(!canBreak()) // Morph and sentry. The printed barrier was lost.
  changeling.marks['gained:virtual'] = 1
  assert.ok(canBreak())
})

test('Target restrictions apply equally to the individual interface and the complete break', () => {
  for (const [id, type] of [
    ['breach', 'barrier'], ['passport', 'code gate'], ['alias', 'sentry'],
    ['tunnel_vision', 'mythic'], ['cyber_cypher', 'code gate'], ['knight', 'barrier'],
    ['ika', 'sentry'], ['living_mural', 'sentry'], ['umbrella', 'code gate'],
    ['alpha', 'mythic'], ['omega', 'mythic'], ['wyrm', 'mythic'], ['atman', 'mythic'],
    ['aghora', 'mythic'], ['penrose', 'barrier'], ['vamadeva', 'mythic'],
  ]) {
    const { g, p, r, ice, menu } = encounter(id, type)
    const allowed = () => menu().some(o => o.breakCount || o.dynamic === 'auto-pump-and-break')
    switch (id) {
      case 'tunnel_vision': g.flags['mark:rd'] = 1; break
      case 'cyber_cypher': r.server = 'rd'; break
      case 'ika': case 'knight': case 'living_mural':
        g.rehost(rez(g, 'ice_wall', 'rd'), p)
        break
      case 'umbrella': break // No Trojan on the encountered ice.
      case 'alpha': rez(g, 'ice_wall'); break
      case 'omega': r.ice = rez(g, 'ice_wall'); break
      case 'wyrm': ice.card.strength = 1; break
      case 'atman': p.counters.power = 1; break
      case 'aghora': ice.card.cost = 4; break
      case 'penrose': g.serial++; break
      case 'vamadeva': r.ice = rez(g, 'enigma'); break
      default: ice.server = 'remote1'
    }
    assert.ok(!allowed(), id)
  }
})

test('Blackstone, Houdini and Fawkes require one stealth credit and keep their boost until run end', () => {
  for (const [id, cost, boost] of [['blackstone', 3, 4], ['houdini', 2, 4], ['fawkes', 3, 3]] as const) {
    const { g, p, menu, r } = encounter(id)
    const pump = () => menu().find(o => o.dynamic === 'pump')
    assert.ok(!pump(), id)
    const cloak = put(g, 'cloak')
    g.runner.credits = cost - 1
    const base = g.strength(p), activation = pump()
    assert.ok(activation?.exec, id)
    play(activation.exec(), d => id === 'fawkes' ? d.options.length - 1 : next(d))
    assert.equal(cloak.counters.credit, 0, id)
    assert.equal(g.runner.credits, 0, id)
    assert.equal(g.strength(p), base + boost, id)
    r.boosts = {}
    assert.equal(g.strength(p), base + boost, id)
    g.run = undefined
    assert.equal(g.strength(p), base, id)
  }
})

test('Corsair spends stealth to reduce the encountered barrier, leaving its own strength unchanged', () => {
  const { g, p, ice, menu, r } = encounter('corsair', 'sentry')
  ice.card.strength = 3
  const cloak = put(g, 'cloak')
  const weaken = () => menu().find(o => o.dynamic === 'pump')
  assert.ok(!weaken())
  ice.card.subtypes = ['barrier']
  const activation = weaken()
  assert.ok(activation?.exec)
  play(activation.exec())
  assert.equal(g.strength(ice), 0)
  assert.equal(g.strength(p), 0)
  assert.equal(cloak.counters.credit, 0)
  assert.equal(g.runner.credits, 30)
  assert.ok(!weaken())
  assert.ok(menu().some(o => o.breakCount))
  r.boosts = {}
  assert.equal(g.strength(ice), 3)
})

test('Crescentus trashes itself to derez the encountered ice only after the last subroutine breaks', () => {
  const { g, ice, menu, r } = encounter('corroder', 'barrier', 2)
  const p = put(g, 'crescentus')
  const derez = () => cardAbilities(g, 'runner', { phase: r.phase }).find(o => o.card === p.uid)
  play(menu().find(o => o.breakSelected)!.breakSelected!([0]))
  assert.ok(!derez())
  play(menu().find(o => o.breakCount)!.exec!())
  const activation = derez()
  assert.ok(activation?.exec)
  play(activation.exec())
  assert.equal(p.zone, 'discard')
  assert.ok(!ice.rezzed)
  assert.equal(g.runner.credits, 28)
})

test('Savant selects pairs against code gates, or all remaining rows when fewer are available', () => {
  const { g, p, menu, broken } = encounter('savant', 'code gate')
  const quote = windowAbilities(g, 'runner', 'encounter-ice').find(o => o.card === p.uid && o.breakQuote)?.breakQuote
  assert.ok(quote)
  assert.equal(canBreak(quote, [1]), false)
  assert.equal(canBreak(quote, [1, 2]), true)
  assert.equal(canBreak(quote, [1, 2, 4]), false)
  assert.equal(canBreak(quote, [0, 1, 2, 3, 4]), true)
  for (const n of [2, 4, 5]) {
    const a = menu().find(o => o.breakCount)
    assert.ok(a?.exec)
    play(a.exec(), d => {
      assert.ok(!d.options.some(o => o.label === 'Done'))
      return 0
    })
    assert.equal(broken(), n)
  }
  assert.equal(g.runner.credits, 24)
})

test('Paying X to break X requires distinct targets through manual selection', () => {
  for (const [id, type] of [['lobisomem', 'barrier'], ['utae', 'code gate'], ['matryoshka', 'sentry']]) {
    const { g, p, r, menu, broken } = encounter(id, type)
    if (id === 'lobisomem') p.counters.power = 1
    if (id === 'matryoshka') g.host(p, add(g, id))
    const a = menu().find(o => o.breakCount === 2)
    assert.ok(a?.exec, id)
    play(a.exec(), d => {
      assert.ok(!d.options.some(o => o.label === 'Done'))
      return 1
    })
    assert.equal(broken(), 2, id)
    assert.ok(r.subs[1].broken && r.subs[2].broken)
    assert.equal(g.runner.credits, 28)
    assert.ok(!menu().some(o => o.breakCount), id)
  }
})

test('CR 9.5.6 · a combined pump needs the matching encounter but the Runner can leave every row intact', () => {
  for (const [id, type] of [['black_orchestra', 'code gate'], ['paperclip', 'barrier'], ['mkultra', 'sentry']]) {
    const { g, ice, p, r, menu, broken } = encounter(id, 'mythic', 1)
    assert.equal(put(g, 'gamedragon_pro').host, p)
    assert.equal(menu().length, 0)
    ice.card.subtypes.push(type)
    r.phase = 'movement'
    assert.ok(!windowAbilities(g, 'runner', 'movement').some(o => o.card === p.uid))
    r.phase = 'encounter-ice'
    const strength = g.strength(p)
    ice.card.strength = strength + 1
    play(menu()[0].exec!(), d => {
      const done = label(d, /^Done$/)
      return done < 0 ? next(d) : done
    })
    assert.equal(broken(), 0)
    const boosts = g.project('corp').events?.flatMap(e => e.kind === 'run' && e.boost ? [e.boost] : [])
    assert.equal(boosts?.at(-1)?.matched, strength + 1, id)
    assert.equal(g.runner.credits, id === 'paperclip' ? 29 : 27)
    play(g.emit('encounterEnd', ice))
    r.boosts = {}
    assert.equal(g.strength(p), strength + (id === 'paperclip' ? 1 : 2))
  }
})

test('Savant uses the pair price on a sentry code gate while still offering the single-row option', () => {
  const { g, ice, p, menu, broken } = encounter('savant', 'code gate', 4)
  ice.card.subtypes.push('sentry')
  const full = windowAbilities(g, 'runner', 'encounter-ice').find(o =>
    o.card === p.uid && o.dynamic === 'auto-pump-and-break')
  assert.ok(full?.exec)
  assert.ok(menu().some(o => o.breakCount === 1))
  assert.ok(menu().some(o => o.breakCount === 2))
  assert.equal(full.creditCost, 4)
  play(full.exec())
  assert.equal(broken(), 4)
  assert.equal(g.runner.credits, 26)
})

test('Archived combined breakers can still resolve an earlier movement-window strength purchase', () => {
  for (const id of ['black_orchestra', 'mkultra', 'paperclip']) {
    const { g, p, r, broken } = encounter(id, 'barrier', 1)
    Object.assign(g, { cardPoolVersion: 5 })
    assert.equal(put(g, 'gamedragon_pro').host, p)
    r.phase = 'movement'
    const before = g.strength(p)
    const boost = windowAbilities(g, 'runner', 'movement').find(o => o.card === p.uid && o.dynamic === 'pump')
    assert.ok(boost?.exec, id)
    play(boost.exec())
    r.phase = 'encounter-ice'
    assert.equal(g.strength(p), before + (id === 'paperclip' ? 1 : 2), id)
    assert.equal(g.runner.credits, id === 'paperclip' ? 29 : 27)
    assert.equal(broken(), 0)
  }
})
