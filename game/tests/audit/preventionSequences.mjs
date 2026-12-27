// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { counters, owns, power, raid, rezzed } from './nativeTable.mjs'
import { browser, runTable } from './runTable.mjs'

const pass = a => a.kind === 'continue'
const panel = seat => seat.p.locator('.task').innerText()

// A payment changes what the other player can prevent. Resolve the same
// packet from both seats, once with damage and once with none.
async function shieldAmbush(width, all) {
  const g = raid('remote1', {
    servers: [
      { id: 'remote1', root: [counters('urtica_cipher', 'advancement', 2)] },
      { id: 'remote2', root: [rezzed('prana_condenser')] },
    ],
    rig: [power('airbladex_jsrf_ed', 3)], runner: { hand: ['cleaver', 'unity'] },
  })
  const [shield] = g.rig
  const t = await runTable(g, width)
  const {runner, corp} = t
  try {
    await runner.pick(pass)
    assert.doesNotMatch(await panel(runner), /Urtica Cipher/)
    await corp.pick(pass)
    assert.match(await panel(runner), /Trash AirbladeX/i)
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
    assert.equal(g.server('remote2').root[0].counters.power, 1)
    assert.match(await panel(runner), /2 prevented/i)
    assert.doesNotMatch(await panel(runner), /flatline risk/i)
    await runner.pick(a => a.mode === (all ? 2 : 1))
    assert.equal(g.runner.hand.length, all ? 2 : 1)
    assert(owns(all ? g.runner.discard : g.rig, shield))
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
  const g = raid('remote1', {
    servers: [{ id: 'remote1', ice: ['palisade'], root: [rezzed('zato_city_grid')] }],
    rig: [power('airbladex_jsrf_ed', 3), 'lucky_charm'], flags: { 'success:hq': 1 },
  })
  const charm = g.rig[1]
  const t = await runTable(g, width)
  const {runner, corp} = t
  try {
    await corp.pick(a => a.pickPurpose === 'fireSub')
    assert.match(await panel(runner), /ZATO City Grid.*#1/i)
    await runner.pick(a => a.answer)
    assert.equal(g.rig[0].counters.power, 2)
    assert.equal(g.server('remote1').ice[0].id, 'palisade')
    await runner.pick(pass)
    assert.match(await panel(runner), /Palisade would end the run/i)
    await runner.pick(a => a.answer)
    assert(owns(g.runner.other, charm))
    assert(g.run)
    await runner.pick(a => a.kind === 'jack-out')
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

// Two copies give a choice of payment, never a choice of order.
async function reduceTrace(width) {
  const g = raid('hq', {
    servers: [{ id: 'hq', ice: ['trebuchet'] }], rig: ['buffer_drive', 'flip_switch', 'flip_switch'],
    corp: { hand: ['offworld_office'] },
  })
  const [drive, first, pay] = g.rig
  const t = await runTable(g, width)
  const { runner, corp } = t
  try {
    if (runner.view().window === 'approach-ice') await runner.pick(pass)
    await runner.pick(pass)
    await corp.pick(a => a.card === drive.uid)
    assert(owns(g.runner.discard, drive))
    assert.match(await panel(runner), /reduce base trace 6 to 0/i)
    assert.match(await panel(runner), /keep all/i)
    await runner.pick(a => a.card === pay.uid)
    assert(owns(g.rig, first))
    assert(owns(g.runner.discard, pay))
    assert.equal(corp.view().traceBid.base, 0)
    await corp.pick(a => a.mode === 0)
    await runner.pick(a => a.mode === 0)
    while (g.run && !runner.view().actions.some(a => a.access === 'steal')) await t.acting().pick(pass)
    assert(runner.view().actions.some(a => a.access === 'steal'))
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
