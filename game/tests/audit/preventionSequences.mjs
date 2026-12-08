// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const pass = a => a.kind === 'continue'
const panel = seat => seat.p.locator('.task').innerText()

async function start(g, width, flow) {
  g.program = (function* () {
    yield* flow
    yield* g.actionPhase(g.active, g[g.active])
  })()
  g.next()
  return runTable(g, width)
}

// A payment changes what the other player can prevent. Resolve the same
// packet from both seats, once with damage and once with none.
async function shieldAmbush(width, all) {
  const g = fixture()
  const trap = put(g, 'urtica_cipher', 'new')
  trap.counters.advancement = 2
  const shield = put(g, 'airbladex_jsrf_ed')
  const condenser = rez(g, 'prana_condenser', 'new')
  add(g, 'cleaver')
  add(g, 'unity')
  const t = await start(g, width, g.makeRun(trap.server))
  const {runner, corp} = t
  try {
    await runner.pick(pass)
    assert.doesNotMatch(await panel(runner), /Urtica Cipher/)
    await corp.pick(pass)
    assert.match(await panel(runner), /spending all 3 trashes/i)
    for (const seat of [corp, runner]) {
      const strip = await seat.p.locator('.incomingDamage').innerText()
      assert.match(strip, /Urtica Cipher/i)
      assert.match(strip, /4 net damage/i)
      assert.match(strip, /flatline risk/i)
    }
    await runner.pick(a => a.mode === 1)
    const credits = g.corp.credits
    assert.match(await panel(corp), /3 net damage incoming/i)
    assert.match(await panel(corp), /gain 3/i)
    await corp.pick(a => a.answer)
    assert.equal(g.corp.credits, credits + 3)
    assert.equal(condenser.counters.power, 1)
    assert.match(await panel(runner), /2 prevented/i)
    assert.doesNotMatch(await panel(runner), /flatline risk/i)
    await runner.pick(a => a.mode === (all ? 2 : 1))
    assert.equal(g.runner.hand.length, all ? 2 : 1)
    assert.equal(shield.zone, all ? 'discard' : 'installed')
    for (const seat of [corp, runner]) {
      assert.equal(seat.view().incomingDamage, undefined)
      const hits = seat.view().events.filter(e => e.kind === 'damage')
      assert.deepEqual(hits.map(e => e.amount), all ? [] : [1])
      if (!all) assert.match(await seat.p.locator('.hitCard').innerText(), /3 prevented/i)
      const blocks = (await seat.receipts()).flatMap(text =>
        [...text.matchAll(/prevented (\d+) net damage.*AirbladeX/gi)].map(match => Number(match[1])))
      assert.deepEqual(blocks, [1, all ? 2 : 1])
    }
    await runner.pick(a => a.access === 'leave')
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

async function stopGrantedAbility(width) {
  const g = fixture()
  const ice = rez(g, 'palisade', 'new')
  rez(g, 'zato_city_grid', ice.server)
  const shield = put(g, 'airbladex_jsrf_ed')
  const charm = put(g, 'lucky_charm')
  g.flags['success:hq'] = 1
  const t = await start(g, width, g.makeRun(ice.server))
  const {runner, corp} = t
  try {
    await corp.pick(a => a.pickPurpose === 'fireSub')
    assert.match(await panel(runner), /ZATO City Grid.*#1/i)
    await runner.pick(a => a.answer)
    assert.equal(shield.counters.power, 2)
    assert.equal(ice.zone, 'installed')
    await runner.pick(pass)
    assert.match(await panel(runner), /Palisade would end the run/i)
    await runner.pick(a => a.answer)
    assert.equal(charm.zone, 'other')
    assert(g.run && !g.run.ended)
    await runner.pick(a => a.kind === 'jack-out')
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

// Two copies give a choice of payment, never a choice of order.
async function reduceTrace(width) {
  const g = fixture()
  const ice = rez(g, 'trebuchet')
  const drive = put(g, 'buffer_drive')
  const first = put(g, 'flip_switch')
  const pay = put(g, 'flip_switch')
  const t = await start(g, width, g.makeRun(ice.server))
  const { runner, corp } = t
  try {
    if (runner.view().window === 'approach-ice') await runner.pick(pass)
    await runner.pick(pass)
    await corp.pick(a => a.card === drive.uid)
    assert.equal(drive.zone, 'discard')
    assert.match(await panel(runner), /reduce base trace 6 to 0/i)
    assert.match(await panel(runner), /keep all/i)
    await runner.pick(a => a.card === pay.uid)
    assert.equal(first.zone, 'installed')
    assert.equal(pay.zone, 'discard')
    assert.equal(corp.view().traceBid.base, 0)
    await corp.pick(a => a.mode === 0)
    await runner.pick(a => a.mode === 0)
    assert(!g.run.flags.noSteal)
  } finally { await t.close() }
}

try {
  for (const width of [390, 568, 1440]) {
    await shieldAmbush(width, true)
    await shieldAmbush(width, false)
    await stopGrantedAbility(width)
    await reduceTrace(width)
    console.log(width, 'prevention resolved')
  }
} finally { await browser.close() }
