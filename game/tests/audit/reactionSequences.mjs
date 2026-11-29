// Order a pair of effects, then follow the suspended choice through nested
// instructions on both seats. Check outcomes as well as public vs private info.
import assert from 'node:assert/strict'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const panel = s => s.p.locator('.task').innerText()
const chooser = s => s.p.locator('dialog[open]')
const commit = s => s.click(s.p.locator('[data-commit-picks]:visible').last())
async function resolve(g, width, flow, play) {
  g.program = (function* () {
    yield* flow
    yield* g.actionPhase(g.active, g[g.active])
  })()
  g.next()
  const t = await runTable(g, width)
  try { await play(t) } finally { await t.close() }
}

async function recover(width) {
  const g = fixture('haas_bioroid_precision_design')
  g.active = 'corp'
  const serum = put(g, 'longevity_serum', 'new')
  serum.counters.advancement = 3
  const recover = add(g, 'seamless_launch')
  const shuffle = add(g, 'hedge_fund')
  await resolve(g, width, g.score(serum), async ({corp, runner}) => {
    assert.match(await panel(corp), /Archives is empty/)
    await corp.pick(a => a.id === serum.id)
    assert.match(await panel(corp), /Pending · Precision Design/)
    for (const p of [recover, shuffle]) await corp.press('.hand .face[data-uid="' + p.uid + '"]')
    await commit(corp)
    assert.match(await chooser(corp).innerText(), /Pending · Precision Design/)
    assert.match(await panel(runner), /Resolving Longevity Serum/i)
    assert.doesNotMatch(await panel(runner), /Seamless Launch|Hedge Fund/)
    await corp.press(chooser(corp).locator('.pickCard').filter({hasText: 'Hedge Fund'}))
    await commit(corp)
    assert.match(await panel(runner), /Resolving Precision Design/i)
    await corp.pick(a => a.card === recover.uid)
    assert.equal(shuffle.zone, 'deck')
    assert.equal(recover.zone, 'hand')
    assert.equal(corp.view().reaction, undefined)
  })
}

async function threshold(width, pool) {
  const g = fixture()
  g.active = 'corp'
  rez(g, 'nico_campaign', 'new')
  const damage = rez(g, 'bladderwort', 'new')
  add(g, 'cleaver')
  g.corp.credits = pool
  await resolve(g, width, g.emit('turnStart'), async ({corp}) => {
    if (pool === 3) {
      assert.match(await panel(corp), /1 net damage/)
      await corp.click('.face[data-uid="' + damage.uid + '"]')
    }
    assert.equal(corp.view().phase, 'action')
    assert.equal(g.corp.credits, pool + 4)
    assert.equal(g.runner.hand.length, pool === 3 ? 0 : 1)
  })
}

// Interleave eligible payouts, a final installment, conditional damage and
// optional draws on sixteen remotes. Resolve the turn from start to finish.
async function crowded(width) {
  const g = fixture()
  g.active = 'corp'
  const nico = [], clearing = []
  for (let i = 0; i < 3; i++) {
    nico.push(rez(g, 'nico_campaign', 'new'))
    nico[i].counters.credit = 9 - i * 3
    rez(g, 'refuge_campaign', 'new')
    rez(g, 'csr_campaign', 'new')
    rez(g, 'ubiquitous_vig', 'new').counters.advancement = i + 1
    clearing.push(rez(g, 'clearinghouse', 'new'))
    clearing[i].counters.advancement = i + 1
  }
  const damage = rez(g, 'bladderwort', 'new')
  g.corp.credits = 3
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  await resolve(g, width, g.emit('turnStart'), async ({corp, runner}) => {
    const row = card => corp.p.locator('.commands [data-aim-card="' + card.uid + '"] [data-action]')
    assert.match(await panel(corp), /16 pending/i)
    assert.match(await panel(corp), /8 payouts/i)
    assert.match(await panel(corp), /stops the damage/)
    await corp.click(row(damage))
    assert.equal(g.runner.hand.length, 4)
    await corp.press(corp.p.getByRole('button', { name: 'Pick one' }))
    const source = row(nico[1])
    if (width === 1440) {
      await source.hover()
      assert(await corp.p.locator('.face[data-uid="' + nico[1].uid + '"][data-aimed-card]').count())
    }
    await corp.click(source)
    assert.equal(nico[0].counters.credit, 9)
    assert.equal(nico[1].counters.credit, 3)
    assert.match(await panel(corp), /7 payouts/i)
    await corp.click('[data-collect]')
    assert.equal(g.corp.credits, 22)
    for (const s of [corp, runner]) assert.match(await s.p.locator('.pilot.corp .changes').innerText(), /\+15₡/)
    assert.equal(nico[0].counters.credit, 6)
    assert.equal(nico[2].zone, 'installed')
    assert.match(await panel(corp), /7 pending/i)
    await corp.click(row(clearing[2]))
    assert.match(await panel(corp), /3 meat damage/)
    await corp.press('.reactionPath summary')
    assert.match(await panel(corp), /CSR Campaign ×3/i)
    assert.equal(runner.view().reaction?.pending, undefined)
    await corp.pick(a => a.answer)
    assert.equal(g.runner.hand.length, 1)
    await corp.click(row(nico[2]))
    assert.equal(nico[2].zone, 'discard')
    for (const p of clearing.slice(0, 2)) {
      await corp.click(row(p))
      await corp.pick(a => a.answer === false)
    }
    for (const draw of [true, false, true]) await corp.pick(a => a.answer === draw)
    assert.equal(g.corp.credits, 25)
    assert.equal(g.corp.hand.length, 3)
    assert.equal(corp.view().phase, 'action')
  })
}

async function enableDraw(width) {
  const g = fixture()
  const virus = put(g, 'fermenter')
  put(g, 'the_nihilist')
  await resolve(g, width, g.emit('turnStart'), async ({corp, runner}) => {
    assert.match(await panel(runner), /Resolving now has no effect/)
    await runner.click('.face[data-uid="' + virus.uid + '"]')
    assert.equal(virus.counters.virus, 2)
    assert.match(await panel(runner), /Spend 2 counters/i)
    await runner.pick(a => a.answer === true)
    assert.equal(virus.counters.virus, 0)
    assert.match(await panel(corp), /let runner draw/i)
    await corp.pick(a => a.answer === false)
    assert.equal(g.runner.hand.length, 2)
  })
}

async function nestedDraw(width) {
  const g = fixture()
  add(g, 'sure_gamble')
  put(g, 'zenit_chip_jz_2mj')
  put(g, 'the_class_act')
  const wanted = add(g, 'cleaver', 'deck')
  const bottom = add(g, 'unity', 'deck')
  const ride = add(g, 'joy_ride')
  await resolve(g, width, g.play(ride), async ({runner, corp}) => {
    await runner.pick(a => a.kind === 'continue')
    assert.match(await panel(runner), /Draw 5 cards/)
    assert.match(await panel(runner), /first draw only/)
    await runner.pick(a => a.id === 'joy_ride')
    const detail = await chooser(runner).innerText()
    assert.match(detail, /Joy Ride/)
    assert.match(detail, /The Class Act/)
    assert.match(detail, /Pending · Zenit Chip/)
    assert.match(detail, /Draw the other 5 cards/)
    assert.doesNotMatch(await panel(corp), /Cleaver|Unity/)
    await runner.pick(a => a.card === bottom.uid)
    assert.equal(g.runner.deck.at(-1), bottom)
    assert.equal(wanted.zone, 'hand')
    assert.equal(g.runner.hand.length, 6)
    const draws = corp.view().events.filter(e => e.kind === 'draw').slice(-2)
    assert.deepEqual(draws.map(e => [e.count, e.source]), [[5, 'joy_ride'], [1, 'zenit_chip_jz_2mj']])
  })
}

// Preventing the first stop with Lucky Charm should close the interrupt
// window. Trying Shred first can leave the Charm for the next barrier.
async function stopRun(width, useCharm) {
  const g = fixture()
  const remote = put(g, 'regolith_mining_license', 'new').server
  const hidden = add(g, 'hedge_fund')
  const inner = rez(g, 'palisade', remote)
  rez(g, 'palisade', remote)
  const charm = put(g, 'lucky_charm')
  const shred = add(g, 'shred')
  g.flags['success:hq'] = 1
  const pass = a => a.kind === 'continue'
  await resolve(g, width, g.play(shred), async ({corp, runner}) => {
    await runner.pick(a => a.mode === remote)
    await runner.pick(pass)
    assert.match(await panel(runner), /1 random card from HQ/)
    assert.doesNotMatch(await panel(runner), /Hedge Fund|Regolith/)
    await runner.pick(a => a.id === (useCharm ? charm.id : shred.id))
    if (useCharm) await runner.pick(a => a.answer)
    else await corp.pick(a => a.answer === false)
    assert.equal(hidden.zone, 'hand')
    await runner.pick(pass)
    assert.equal(g.run.ice, inner)
    assert.match(await runner.p.locator('.relayEffect').innerText(), /Shred won’t apply again/i)
    await runner.pick(pass)
    if (useCharm) {
      assert.equal(g.run, undefined)
      assert.equal(hidden.zone, 'hand')
    } else {
      assert.equal(runner.view().focus?.id, charm.id)
      await runner.pick(a => a.answer)
      assert(!g.run.ended)
    }
    assert.equal(charm.zone, 'other')
  })
}

try {
  await Promise.all([1440, 390, 568].map(async w => {
    await crowded(w)
    await recover(w)
    await threshold(w, 3)
    await threshold(w, 4)
    await nestedDraw(w)
    await enableDraw(w)
    await stopRun(w, true)
    await stopRun(w, false)
    console.log(w, 'both seats resolved chains')
  }))
} finally { await browser.close() }
