// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const pass = a => a.kind === 'continue'
const panel = seat => seat.p.locator('.fundingPanel').innerText()

async function start(g, width, flow) {
  g.program = (function* () {
    yield* flow
    yield* g.actionPhase(g.active, g[g.active])
  })()
  g.next()
  return runTable(g, width)
}

// Unity's shortcut pays for two individual breaks. Bad publicity
// covers the first, Overclock covers the second and the pool stays put.
async function overclock(width) {
  const g = fixture()
  const event = add(g, 'overclock')
  put(g, 'unity')
  rez(g, 'whitespace', 'rd')
  g.corp.badPub = 1
  g.program = g.actionPhase(g.active, g.runner)
  g.next()
  const t = await runTable(g, width)
  const { runner, corp } = t
  try {
    await runner.pick(a => a.kind === 'play')
    await runner.pick(a => a.mode === 'rd')
    await runner.pick(a => a.dynamic === 'auto-pump-and-break')
    assert.equal(g.runner.credits, 29)
    assert.equal(event.counters.credit, 4)
    for (const s of [runner, corp]) {
      const changes = s.p.locator('.pilot.runner .changes')
      assert.match(await changes.getAttribute('aria-description'), /−1 credit from run credits · −1 credit from Overclock/)
      assert.equal(await changes.locator('.paymentAmount').innerText(), '−2₡')
    }
    await runner.pick(a => a.kind === 'jack-out')
    assert.equal(event.zone, 'discard')
    await runner.press('.pilot.runner .changes')
    const details = await runner.p.locator('dialog[open]').innerText()
    assert.match(details, /4 credits expired/)
    assert.match(details, /Run 1₡ \+ Overclock 1₡/)
  } finally { await t.close() }
}

// A hidden R&D trash split across five sources. Duplicates keep their
// names while the player assigns credits. No early debit or disclosure.
async function trash(width) {
  const g = fixture()
  g.manualFunding.runner = true
  g.corp.badPub = 1
  const top = add(g, 'superdeep_borehole', 'deck')
  const tools = [put(g, 'azimat'), put(g, 'cezve'), put(g, 'cezve')]
  const t = await start(g, width, g.makeRun('rd'))
  const { runner, corp } = t
  try {
    await runner.pick(pass)
    await runner.pick(a => a.access === 'trash')
    for (const [i, n] of [1, 2, 1, 1].entries()) {
      assert.match(await panel(runner), /Trash · Superdeep Borehole/i)
      assert.equal(runner.view().funding.cost, 6)
      assert(!JSON.stringify(runner.view().funding).includes(top.uid))
      assert(!corp.view().funding)
      assert.doesNotMatch(JSON.stringify(corp.view()), /superdeep.borehole/i)
      assert.deepEqual(tools.map(p => p.counters.credit), [2, 2, 2])
      assert.equal(g.run.credits, 1)
      if (i >= 2) {
        const source = runner.p.locator('.fundingSource')
        assert((await source.innerText()).includes('Cezve #' + (i - 1)))
        assert.equal(await runner.p.locator('[data-paying]').getAttribute('data-uid'), tools[i - 1].uid)
      }
      if (i === 3) assert.match(await panel(runner), /Pool pays 1₡/i)
      await runner.pick(a => a.mode === n)
    }
    assert.equal(g.runner.credits, 29)
    assert.deepEqual(tools.map(p => p.counters.credit), [0, 1, 1])
    assert.equal(top.zone, 'discard')
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

async function grid(width) {
  const g = fixture()
  g.manualFunding.corp = true
  g.corp.credits = 2
  const local = rez(g, 'mahkota_langit_grid')
  const distant = rez(g, 'mahkota_langit_grid', 'rd')
  const ice = put(g, 'palisade', 'hq')
  const t = await start(g, width, g.makeRun('hq'))
  const { runner, corp } = t
  try {
    if (t.acting() === runner) await runner.pick(pass)
    await corp.pick(a => a.kind === 'rez' && a.card === ice.uid)
    assert.match(await panel(corp), /Rez · Palisade/i)
    assert.match(await panel(corp), /Mahkota Langit Grid · HQ/i)
    assert.match(await panel(corp), /Use at least 1₡/i)
    assert(!corp.view().funding.sources.some(s => s.uid === distant.uid))
    assert(!runner.view().funding)
    assert.doesNotMatch(JSON.stringify(runner.view()), /palisade/i)
    await corp.press('.fundingSource button')
    assert.match(await corp.p.locator('dialog[open]').innerText(), /Mahkota/i)
    await corp.p.keyboard.press('Escape')
    await corp.pick(a => a.mode === 2)
    assert.equal(g.corp.credits, 1)
    assert.equal(local.counters.credit, 0)
    assert.equal(distant.counters.credit, 2)
    assert(ice.rezzed)
    await runner.pick(pass)
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

async function aircheck(width) {
  const g = fixture()
  g.manualFunding.runner = true
  const top = add(g, 'superdeep_borehole', 'deck')
  const kit = put(g, 'penumbral_toolkit')
  const event = add(g, 'aircheck')
  const t = await start(g, width, g.play(event))
  const { runner } = t
  try {
    await runner.pick(a => a.mode === 'rd')
    await runner.pick(pass)
    await runner.pick(a => a.access === 'trash')
    assert.match(await panel(runner), /Credit pool locked/i)
    assert.match(await panel(runner), /Penumbral Toolkit.*trashed when empty/i)
    assert.match(await runner.p.locator('[data-empties]').innerText(), /Use 2₡/i)
    const before = g.runner.credits
    await runner.pick(a => a.mode === 2)
    assert.equal(g.runner.credits, before)
    assert.equal(top.zone, 'discard')
    assert.equal(kit.zone, 'discard')
  } finally { await t.close() }
}

async function stealth(width) {
  const g = fixture()
  g.corp.badPub = 1
  g.manualFunding.runner = true
  rez(g, 'karuna')
  const taka = put(g, 'trickster_taka')
  taka.counters.credit = 2
  const mantle = put(g, 'mantle')
  put(g, 'afterimage')
  const cezve = put(g, 'cezve')
  const t = await start(g, width, g.makeRun('hq'))
  const { runner } = t
  try {
    if (runner.view().window === 'approach-ice') await runner.pick(pass)
    await runner.pick(a => a.answer)
    assert.match(await panel(runner), /Stealth credits only/i)
    assert.deepEqual(runner.view().funding.sources.map(s => s.uid), [taka.uid, mantle.uid])
    await runner.pick(a => a.mode === 1)
    assert.equal(taka.counters.credit, 1)
    assert.equal(mantle.counters.credit, 0)
    assert.equal(cezve.counters.credit, 2)
    assert.equal(g.run.credits, 1)
    assert.equal(g.runner.credits, 30)
    await runner.pick(a => a.kind === 'jack-out')
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

try {
  for (const width of [390, 568, 1440]) {
    await stealth(width)
    await overclock(width)
    await trash(width)
    await grid(width)
    await aircheck(width)
    console.log(width, 'payments resolved')
  }
} finally { await browser.close() }
