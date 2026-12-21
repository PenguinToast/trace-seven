import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { actions } from './driver.ts'
import { attack, choose, resolve, rez, rig, site } from './iceFixture.ts'

test('Below 3 credits LLDS can only sacrifice itself to save hardware from Trebuchet', () => {
  for (const protect of [true, false]) {
    const g = attack('trebuchet', { rig: ['llds_energy_regulator', 'desperado'], runner: { credits: 2 } })
    const [source, target] = g.rig
    choose(g, target.id)
    assert.equal(g.project('runner').prompt, 'Trash LLDS Energy Regulator to protect a card?')
    assert.equal(g.project('corp').prompt, undefined)
    choose(g, protect ? target.id : 'decline')
    assert.equal(g.runner.credits, 2)
    assert.deepEqual(g.rig, [protect ? target : source])
    assert.ok(g.runner.discard.includes(protect ? source : target))
  }
})

// Choosing, ordering, installing and advancing cards during encounters.
test('Optional draws and advancements resolve the chosen number', () => {
  for (const n of [0, 1, 2, 3]) {
    const g = attack('gatekeeper')
    const atlas = g.corp.hand.find(p => p.id === 'project_atlas')!
    resolve(choose(g, '#' + n, n ? 'project_atlas' : 'decline'))
    assert.equal(g.corp.hand.length, 4 + n - Number(n > 0))
    assert.equal(g.corp.deck.includes(atlas), n > 0)

    const o = attack('otoroshi', { neighbors: [{ id: 'remote1', root: ['project_atlas'] }] })
    resolve(choose(o, 'project_atlas'), { advancements: '#' + n, 'pay-or-access': 'pay' })
    assert.equal(o.runner.credits, 13)
    assert.equal(site(o, 'remote1').root[0].counters.advancement || 0, n)
    if (n > 2) continue
    const v = attack('vampyronassa')
    resolve(choose(v, '#' + n))
    assert.equal(v.corp.hand.length, 4 + n)
    assert.equal(v.runner.hand.length, 3)
    const h = attack('herald', { inner: ['ice_wall'] })
    resolve(choose(h, 'ice_wall'), { 'advancement-amount': '#' + n })
    assert.equal(h.corp.credits, 18 - n)
    assert.equal(site(h).ice[0].counters.advancement || 0, n)
  }
  for (const id of ['herald', 'otoroshi']) {
    const g = attack(id, { neighbors: [{ id: 'remote1', root: ['project_atlas'] }] })
    choose(g, 'decline')
    assert.equal(g.run?.phase, 'movement')
    assert.equal(g.corp.credits, id === 'herald' ? 18 : 16)
    assert.equal(g.runner.credits, 16)
    assert.equal(site(g, 'remote1').root[0].counters.advancement || 0, 0)
  }
})

for (const use of [true, false]) test('Advancement targets and costs on ' + (use ? 'placement' : 'decline'), () => {
  for (const id of ['akhet', 'oduduwa', 'syailendra', 'matrix_analyzer']) {
    const setup = { inner: ['ice_wall'] }
    const g = id === 'matrix_analyzer' ? rez(id, setup) : attack({ id, counters: { advancement: 3 } }, setup)
    const target = use ? 'ice_wall' : id === 'akhet' ? 'corroder' : 'decline'
    choose(g, target)
    if (id === 'syailendra') choose(g, target)
    resolve(g)
    assert.equal(site(g).ice[0].counters.advancement || 0, !use ? 0 : id === 'oduduwa' ? 4 : id === 'syailendra' ? 2 : 1)
    if (id === 'akhet') assert.equal(g.rig[0].counters.advancement || 0, Number(!use))
    if (id === 'matrix_analyzer') assert.equal(g.corp.credits, 15 - Number(use))
  }
  const g = attack({ id: 'mestnichestvo', counters: { advancement: 1 } })
  resolve(choose(g, use ? 'yes' : 'no'))
  assert.equal(site(g).ice[0].counters.advancement || 0, Number(!use))
  assert.equal(g.runner.credits, use ? 10 : 13)
})

test('Wave and Dark Pool may skip a search, fail to find, or reveal exactly one card', () => {
  for (const path of [['no'], ['yes', 'decline'], ['yes', 'ballista']]) {
    const g = rez('wave'), found = path[1] === 'ballista'
    const waveDeck = g.corp.deck.slice()
    resolve(choose(g, path[0]), { 'ice-to-reveal': found ? 'ballista' : 'decline' })
    assert.equal(g.corp.hand.length, 4 + Number(found))
    if (path[0] === 'no') assert.deepEqual(g.corp.deck, waveDeck)
    if (found) assert.equal(g.corp.hand.at(-1)?.id, 'ballista')
    const pool = attack('reboot_dark_pool')
    const poolDeck = pool.corp.deck.slice()
    resolve(choose(pool, path[0]), { 'play-operation': found ? 'hedge_fund' : 'decline' })
    if (path[0] === 'no') assert.deepEqual(pool.corp.deck, poolDeck)
    assert.equal(pool.corp.credits, found ? 21 : 16)
    assert.equal(pool.corp.discard.some(p => p.id === 'hedge_fund'), found)
  }
})

test('NEXT Sapphire resolves the draw, Archives and HQ selections separately', () => {
  for (const doAll of [true, false]) {
    const g = attack('next_sapphire')
    resolve(choose(g, ...doAll ? ['#positive', 'adonis_campaign', 'ice_wall'] : ['#zero', 'decline', 'decline']))
    assert.equal(g.corp.hand.length, 4 + Number(doAll))
    assert.equal(g.corp.hand.some(p => p.id === 'adonis_campaign'), doAll)
    assert.equal(g.corp.hand.some(p => p.id === 'ice_wall'), !doAll)
  }
})

test('Yagura and Ezam can leave the original top card or move it to the bottom', () => {
  for (const id of ['yagura', 'ezam']) for (const bottom of [true, false]) {
    const g = attack(id), top = g.corp.deck[0]
    resolve(choose(g, bottom ? 'yes' : 'no'))
    assert.equal(g.corp.deck.at(bottom ? -1 : 0), top)
    if (id === 'yagura') assert.equal(g.runner.hand.length, 4)
    else assert.equal(g.strength(site(g).ice[0]), cards[id].strength! + 1)
  }
})

test('Lethe may move an Archives card to either end of R&D before returning a Runner card', () => {
  for (const side of ['decline', 'top', 'bottom']) {
    const g = attack('lethe'), archive = g.corp.discard[1], target = g.rig[1]
    choose(g, side === 'decline' ? side : archive.id)
    resolve(g, { 'top-or-bottom-of-rd': side === 'bottom' ? side : 'top', 'return-to-grip': target.id })
    assert.equal(g.corp.discard.length, side === 'decline' ? 2 : 1)
    assert.ok(g.runner.hand.includes(target))
    if (side === 'decline') assert.ok(g.corp.discard.includes(archive))
    else assert.equal(g.corp.deck.at(side === 'bottom' ? -1 : 0), archive)
  }
})

test('Searches, draw and ordering effects reach the chosen R&D copies', () => {
  const h = attack({ id: 'hortum', counters: { advancement: 3 } })
  resolve(choose(h, 'ballista'), { 'select-cards': 'decline' })
  assert.equal(h.corp.hand.length, 5)
  assert.equal(h.corp.credits, 20)
  const w = attack('watchtower')
  resolve(choose(w, 'offworld_office'))
  assert.equal(w.corp.hand.at(-1)!.id, 'offworld_office')
  const k = attack('knowledge_seeker')
  resolve(choose(k, 'palisade', 'hedge_fund', 'ballista'))
  assert.deepEqual(k.corp.deck.slice(0, 4).map(p => p.id), ['palisade', 'hedge_fund', 'ballista', 'hedge_fund'])
  const e = attack('errand_boy')
  resolve(choose(e, 'credit', 'draw', 'credit'))
  assert.equal(e.corp.hand.length, 5)
  assert.equal(e.corp.credits, 18)
})

test('The Corp and Runner select exact cards for forced discards and returns', () => {
  const g = attack('harvester')
  resolve(choose(g, 'corroder', 'akamatsu_mem_chip', 'daily_casts', 'corroder', 'daily_casts', 'aurora'))
  assert.ok(g.runner.hand.every(p => p.card.type === 'event'))
  assert.equal(g.runner.hand.length, 5)
  const w = attack('weir')
  resolve(choose(w, 'akamatsu_mem_chip'))
  assert.equal(w.runner.discard.at(-1)!.id, 'akamatsu_mem_chip')
  const d = attack('data_loop')
  resolve(choose(d, 'akamatsu_mem_chip', 'daily_casts'))
  assert.deepEqual(d.runner.deck.slice(0, 2).map(p => p.id), ['akamatsu_mem_chip', 'daily_casts'])
  const j = attack('jua')
  resolve(choose(j, 'corroder', 'aurora', 'aurora'))
  assert.equal(j.runner.deck[0].id, 'aurora')
  assert.equal(j.rig[0].id, 'corroder')
  const h = attack('hailstorm'), gone = h.runner.discard[1]
  resolve(choose(h, gone.id))
  assert.ok(!h.runner.discard.includes(gone))
})

for (const id of ['owl', 'sherlock_1_0', 'sherlock_2_0']) test(cards[id].title + ' returns programs to the correct end of the stack', () => {
  const g = attack(id), [first, second] = g.rig
  resolve(g)
  if (id === 'owl') assert.equal(g.runner.deck[0], first)
  else if (id === 'sherlock_1_0') assert.deepEqual(g.runner.deck.slice(0, 2), [second, first])
  else assert.deepEqual(g.runner.deck.slice(-2), [first, second])
})

test('Ablative Barrier installs the chosen non-agenda from HQ or Archives elsewhere', () => {
  for (const target of ['ice_wall', 'pad_campaign', 'wall_of_static', 'adonis_campaign', 'decline']) {
    const g = rez('ablative_barrier', { corp: { scored: ['project_atlas', 'hostile_takeover'] } })
    const p = [...g.corp.hand, ...g.corp.discard].find(c => c.id === target)
    assert.ok(!actions(g).some(a => a.id === 'project_atlas'))
    resolve(choose(g, target))
    if (p) assert.ok(g.servers.some(s => s.id !== 'hq' && [...s.ice, ...s.root].includes(p)))
    else assert.equal(g.corp.hand.length + g.corp.discard.length, 6)
  }
})

test('Crick and Ansel recover an installed copy from Archives', () => {
  for (const target of ['wall_of_static', 'adonis_campaign']) for (const id of ['crick', 'ansel_1_0']) {
    const g = attack(id), p = g.corp.discard.find(t => t.id === target)!
    if (id === 'ansel_1_0') choose(g, 'crypsis')
    resolve(choose(g, target))
    assert.ok(g.servers.some(s => [...s.ice, ...s.root].includes(p)))
  }
})

test('Optional installation, recovery and protection alter only the paying side', () => {
  for (const use of [true, false]) {
    const a = attack('architect'), first = a.corp.deck[1]
    resolve(choose(a, use ? 'ballista' : 'decline'), { 'install-corp-card': 'decline' })
    assert.equal(a.corp.deck.includes(first), !use)
    const d = attack('drafter')
    resolve(choose(d, use ? 'adonis_campaign' : 'decline'), { 'install-corp-card': 'decline' })
    assert.equal(d.corp.hand.length, use ? 5 : 4)
    assert.equal(d.corp.discard.length, use ? 1 : 2)
    assert.equal(d.corp.hand.some(p => p.id === 'adonis_campaign'), use)
    const v = attack('vasilisa', { inner: ['ice_wall'] })
    resolve(choose(v, use ? 'ice_wall' : 'decline'))
    assert.equal(site(v).ice[0].counters.advancement || 0, Number(use))
    assert.equal(v.corp.credits, 16 - Number(use))
    const h = attack('anvil', { inner: ['ice_wall'] })
    resolve(choose(h, use ? 'ice_wall' : 'decline'))
    assert.equal(site(h).ice.length, 2 - Number(use))
    assert.equal(h.rig.length, rig.length - 1)
    for (const id of ['howler', 'minelayer', 'bran_1_0']) {
      const g = attack(id, { corp: { hand: ['eli_1_0'] } })
      resolve(choose(g, use ? 'eli_1_0' : 'decline'), { 'install-replacement': 'decline' })
      assert.equal(g.corp.hand.length, Number(!use))
      assert.equal(site(g).ice.length, 1 + Number(use))
      if (use && id === 'howler') assert.equal(site(g).ice[0].rezzed, true)
    }
  }
})

test('Bloom installs away from the attacked server or directly inward', () => {
  for (const dest of ['rd', 'hq', 'archives', 'new', 'inward']) {
    const server = dest === 'hq' ? 'rd' : 'hq'
    const g = attack('bloom', { server })
    choose(g, dest === 'inward' ? 'decline' : 'ice_wall')
    resolve(g, {
      'install-ice': dest === 'inward' ? 'ice_wall' : 'decline',
      server: dest === 'inward' ? 'rd' : dest, 'install-replacement': 'decline',
    })
    const installed = g.servers.find(s => s.ice[0]?.id === 'ice_wall')!
    assert.ok(installed)
    if (dest === 'new') assert.ok(installed.id.startsWith('remote'))
    else assert.equal(installed.id, dest === 'inward' ? server : dest)
    assert.equal(g.corp.credits, 16)
  }
})

test('Bloop, Magnet and Bumi select a particular harmonic or hosted program during rez', () => {
  const config = { inner: [{ id: 'pulse', hosted: ['parasite'] }, { id: 'wave', hosted: ['knight'] }] }
  const b = rez('bloop', config)
  choose(b, 'wave')
  assert.deepEqual(site(b).ice.map(i => i.rezzed), [true, false, true])
  const m = rez('magnet', config)
  choose(m, 'knight')
  assert.equal(m.hosted(site(m).ice[2])[0].id, 'knight')
  for (const use of [false, true]) {
    const g = rez('bumi_1_0', config)
    choose(g, use ? 'parasite' : 'decline')
    assert.equal(g.runner.discard.some(p => p.id === 'parasite'), use)
  }
})

test('Macrophage purges virus counters, trashes one selected virus and removes a different one', () => {
  const g = attack('macrophage', { rig: [{ id: 'crypsis', counters: { virus: 2 } }, 'datasucker'] })
  const [keep, trash] = g.rig, heap = g.runner.discard[0]
  choose(g, '#zero', '#zero', '#zero', '#zero', 'datasucker', '#zero', '#zero', 'crypsis')
  resolve(g)
  assert.ok(!g.run)
  assert.ok(!keep.counters.virus)
  assert.ok(g.rig.includes(keep))
  assert.ok(g.runner.discard.includes(trash))
  assert.ok(g.runner.other.includes(heap))
})

test('Builder can split advances and Metamorph exchanges the two selected pieces of ice', () => {
  const inner = ['ice_wall', 'fire_wall', 'pup']
  const b = attack('builder', { inner })
  resolve(choose(b, 'fire_wall', 'ice_wall'))
  assert.deepEqual(site(b).ice.map(t => t.counters.advancement || 0), [1, 1, 0, 0])
  const g = attack('metamorph', { inner })
  resolve(choose(g, 'pup', 'ice_wall'))
  assert.deepEqual(site(g).ice.map(t => t.id), ['pup', 'fire_wall', 'ice_wall', 'metamorph'])
})

test('Data Hound trashes one revealed card and changes only the looked-at prefix', () => {
  const g = attack('data_hound'), deck = [...g.runner.deck]
  choose(g, '#positive', '#zero', 'sure_gamble', 'corroder')
  resolve(g)
  assert.deepEqual(g.runner.deck, [deck[2], deck[0], ...deck.slice(3)])
  assert.ok(g.runner.discard.includes(deck[1]))
})

test('Kitsune and Otoroshi let the Runner steal the exact accessed agenda', () => {
  for (const id of ['kitsune', 'otoroshi']) {
    const g = attack(id, { neighbors: [{ id: 'remote1', root: ['project_atlas'] }] })
    const target = id === 'kitsune' ? g.corp.hand.at(-1)! : site(g, 'remote1').root[0]
    choose(g, target.id)
    if (id === 'otoroshi') choose(g, '#3', 'access')
    resolve(g)
    assert.ok(g.runner.scored.includes(target))
    assert.equal(g.corp.discard.some(c => c.id === id), id === 'kitsune')
  }
})

test('Sadaka draws from its rearranged cards then exchanges the chosen HQ card for a resource', () => {
  const g = attack('sadaka'), target = g.rig.at(-1)!
  const rest = g.corp.deck.slice(3)
  choose(g, 'order')
  assert.deepEqual(g.corp.deck.slice(3), rest)
  choose(g, 'ballista', 'hedge_fund', 'yes', 'pad_campaign')
  assert.ok(g.corp.discard.some(t => t.id === 'pad_campaign'))
  resolve(choose(g, a => a.card === target.uid))
  assert.ok(g.corp.hand.some(t => t.id === 'ballista'))
  assert.ok(g.runner.discard.includes(target))
  assert.equal(g.rig.filter(p => p.id === 'daily_casts').length, 1)
  const m = attack('miraju')
  resolve(choose(m, 'yes', 'ice_wall'))
  assert.equal(m.corp.hand.length, 4)
  assert.ok(m.corp.deck.some(p => p.id === 'ice_wall'))
})

test('Wendigo suppresses only the designated installed program for this run', () => {
  const g = attack('wendigo')
  resolve(choose(g, 'crypsis'))
  for (const tool of g.rig) assert.equal(Boolean(g.run!.flags['noUse:' + tool.uid]), tool.id === 'crypsis')
})
