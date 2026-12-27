// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { credit, hidden, payment, raid, start } from './nativeTable.mjs'
import { browser, runTable } from './runTable.mjs'

const pass = a => a.kind === 'continue'
const panel = seat => seat.p.locator('.fundingPanel').innerText()
const sources = seat => seat.p.locator('.fundingRow')
async function assign(seat, i, amount) {
  const input = sources(seat).nth(i).locator('input')
  await input.fill(String(amount))
  await input.press('Enter')
}
const pay = seat => seat.click('.fundingFooter .primary')

// Unity's shortcut pays for two individual breaks. Bad publicity
// covers the first, Overclock covers the second and the pool stays put.
async function overclock(width) {
  const g = start({
    rig: ['unity'], runner: { hand: ['overclock'] }, servers: [{ id: 'rd', ice: ['whitespace'] }],
  }, { badPub: 1 })
  const t = await runTable(g, width)
  const { runner, corp } = t
  try {
    await runner.pick(a => a.kind === 'play')
    await runner.pick(a => a.mode === 'rd')
    await runner.pick(a => a.dynamic === 'auto-pump-and-break')
    assert.equal(g.runner.credits, 29)
    assert.equal(g.run.credits, 4)
    for (const s of [runner, corp]) {
      const log = await s.openLog()
      const action = log.locator('.eventLine').filter({ has: s.p.getByRole('button', { name: /Unity fully breaks Whitespace/i }) })
      await action.waitFor()
      assert.match(await action.innerText(), /2₡/)
      assert.doesNotMatch(await log.innerText(), /Unity breaks 1 subroutine|Run 1₡ \+ Overclock 1₡/)
      await s.press(action.locator('.eventExpand'))
      const details = await action.locator('.eventReceipt').innerText()
      assert.match(details, /−2₡ from Run 1₡ \+ Overclock 1₡/)
      assert.match(details, /#1.*#2/s)
      const source = action.getByRole('button', { name: 'Inspect Overclock', exact: true })
      if (width === 1440) {
        await source.hover()
        await log.locator('.eventPreview img[alt="Overclock"]').waitFor()
      }
      await s.press(source)
      const inspector = s.p.locator('dialog[open] .details')
      assert.equal(await inspector.locator('h2').first().textContent(), 'Overclock')
      await s.p.keyboard.press('Escape')
      await inspector.waitFor({ state: 'hidden' })
      assert.equal(await action.locator('.eventExpand').getAttribute('aria-expanded'), 'true')
      await s.p.keyboard.press('Escape')
      await log.waitFor({ state: 'hidden' })
    }
    await runner.pick(a => a.kind === 'jack-out')
    assert(g.runner.discard.some(f => f.id === 'overclock'))
    const details = (await runner.receipts()).join('\n')
    assert.match(details, /4₡ expired/)
    assert.match(details, /Run 1₡ \+ Overclock 1₡/)
  } finally { await t.close() }
}

// The full price and the subsequent reward are separate transactions.
// Both seats should see them before opening the strength and break details.
async function breakReward(width) {
  const g = raid('rd', {
    rig: ['bukhgalter'], servers: [{ id: 'rd', ice: ['karuna'] }],
  }, { badPub: 1 })
  const t = await runTable(g, width)
  try {
    await t.runner.pick(a => a.dynamic === 'auto-pump-and-break')
    assert.equal(g.runner.credits, 29)
    for (const s of [t.runner, t.corp]) {
      const log = await s.openLog()
      // Wide logs default to showing timestamps beside the captions.
      await log.locator('.eventTimeMode').selectOption('off')
      const lines = log.locator('.eventLine')
      const last = (await lines.allInnerTexts()).slice(-2).map(text => text.trim())
      assert.deepEqual(last, ['Bukhgalter fully breaks Karunā · 4₡', 'Runner gains 2₡ · Bukhgalter'])
      const action = lines.nth(-2)
      await s.press(action.locator('.eventExpand'))
      const details = await action.locator('.eventReceipt').innerText()
      assert.match(details, /Strength 1 → 3 · 2₡/)
      assert.match(details, /Break #1, #2 · 2₡/)
      assert.match(details, /Run 1₡ \+ Pool 3₡/)
      assert.doesNotMatch(details, /Refund|\+2₡/)
    }
  } finally { await t.close() }
}

// A hidden R&D trash split across five sources. Duplicates keep their
// names while the player assigns credits. No early debit or disclosure.
async function trash(width) {
  const g = raid('rd', {
    rig: ['azimat', 'cezve', 'cezve'].map(id => credit(id, 2)), corp: { deck: ['superdeep_borehole'] },
  }, { badPub: 1, timing: payment('runner') })
  const t = await runTable(g, width)
  const { runner, corp } = t
  try {
    await runner.pick(pass)
    await runner.pick(a => a.access === 'trash')
    for (const [i, n] of [1, 2, 1, 1].entries()) {
      assert.match(await panel(runner), /Trash · Superdeep Borehole/i)
      assert.equal(runner.view().funding.cost, 6)
      assert(!JSON.stringify(runner.view().funding.sources).includes('superdeep_borehole'))
      assert(!corp.view().funding)
      assert.doesNotMatch(JSON.stringify({ ...corp.view(), decklist: undefined }), /superdeep.borehole/i)
      assert.deepEqual(g.rig.map(p => p.counters.credit ?? 0), [2, 2, 2])
      assert.equal(g.run.credits, 1)
      if (i >= 2) {
        const row = sources(runner).nth(i)
        assert((await row.innerText()).includes('Cezve #' + (i - 1)))
        await assign(runner, i, 0)
        const card = runner.p.locator('.rig [data-paying][data-uid="' + g.rig[i - 1].uid + '"]')
        await runner.press(card)
        assert.equal(await row.locator('input').inputValue(), '1')
        assert.equal(await row.getAttribute('data-focused'), 'true')
        assert.equal((await runner.sent()).length, 0)
      } else await assign(runner, i, n)
    }
    assert.equal(await sources(runner).last().locator('input').inputValue(), '1')
    await pay(runner)
    assert.equal(g.runner.credits, 29)
    assert.deepEqual(g.rig.map(p => p.counters.credit ?? 0), [0, 1, 1])
    assert(g.corp.discard.some(f => f.id === 'superdeep_borehole'))
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

async function grid(width) {
  const grid = { ...credit('mahkota_langit_grid', 2), rezzed: true }
  const g = raid('hq', {
    corp: { credits: 2 }, servers: [{ id: 'hq', ice: [hidden('palisade')], root: [grid] }, { id: 'rd', root: [grid] }],
  }, { timing: payment('corp') })
  const ice = g.server('hq').ice[0], distant = g.server('rd').root[0]
  const t = await runTable(g, width)
  const { runner, corp } = t
  try {
    if (t.acting() === runner) await runner.pick(pass)
    await corp.pick(a => a.kind === 'rez' && a.card === ice.uid)
    assert.match(await panel(corp), /Rez · Palisade/i)
    assert.match(await panel(corp), /Mahkota Langit Grid · HQ/i)
    assert.equal(await sources(corp).first().locator('input').getAttribute('aria-valuemin'), '1')
    assert(!corp.view().funding.sources.some(s => s.uid === distant.uid))
    assert(!runner.view().funding)
    assert.doesNotMatch(JSON.stringify(runner.view()), /palisade/i)
    await corp.press('.fundingLabel button')
    assert.match(await corp.p.locator('dialog[open]').innerText(), /Mahkota/i)
    await corp.p.keyboard.press('Escape')
    await corp.press('.fundingClear')
    assert.equal(await sources(corp).first().locator('input').inputValue(), '0')
    await assign(corp, 0, 2)
    assert.equal(await sources(corp).last().locator('input').inputValue(), '0')
    assert(await corp.p.locator('.fundingFooter .primary').isDisabled())
    await assign(corp, 1, 1)
    await pay(corp)
    assert.equal(g.corp.credits, 1)
    assert.equal(g.server('hq').root[0].counters.credit ?? 0, 0)
    assert.equal(g.server('rd').root[0].counters.credit, 2)
    assert(g.server('hq').ice[0].rezzed)
    await runner.pick(pass)
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

async function aircheck(width) {
  const g = start({
    rig: [credit('penumbral_toolkit', 4)], corp: { deck: ['superdeep_borehole'] }, runner: { hand: ['aircheck'] },
  }, { timing: payment('runner') })
  g.pick(a => a.kind === 'play')
  const t = await runTable(g, width)
  const { runner } = t
  try {
    await runner.pick(a => a.mode === 'rd')
    await runner.pick(pass)
    await runner.pick(a => a.access === 'trash')
    assert.match(await panel(runner), /Credit pool locked/i)
    const before = g.runner.credits
    await assign(runner, 0, 2)
    assert.match(await panel(runner), /Penumbral Toolkit.*Trashes this card/is)
    await pay(runner)
    assert.equal(g.runner.credits, before)
    assert(g.corp.discard.some(f => f.id === 'superdeep_borehole'))
    assert(g.runner.discard.some(f => f.id === 'penumbral_toolkit'))
  } finally { await t.close() }
}

async function stealth(width) {
  const g = raid('hq', {
    rig: [credit('trickster_taka', 2), credit('mantle', 1), 'afterimage', credit('cezve', 2)],
    servers: [{ id: 'hq', ice: ['karuna'] }],
  }, { timing: payment('runner'), badPub: 1 })
  const [taka, mantle] = g.rig
  const t = await runTable(g, width)
  const { runner } = t
  try {
    if (runner.view().window === 'approach-ice') await runner.pick(pass)
    await runner.pick(a => a.answer)
    assert.match(await panel(runner), /Stealth credits only/i)
    assert.deepEqual(runner.view().funding.sources.map(s => s.uid), [taka.uid, mantle.uid])
    await assign(runner, 0, 1)
    await pay(runner)
    assert.deepEqual([0, 1, 3].map(i => g.rig[i].counters.credit ?? 0), [1, 0, 2])
    assert.equal(g.run.credits, 1)
    assert.equal(g.runner.credits, 30)
    // On phones Jack out can replace Pay under the finger. Movement
    // ignores double taps, so start a fresh gesture for the next action.
    if (width < 600) await runner.p.waitForTimeout(600)
    await runner.pick(a => a.kind === 'jack-out')
    assert.equal(g.run, undefined)
  } finally { await t.close() }
}

try {
  for (const width of [390, 568, 1440]) {
    await stealth(width)
    await overclock(width)
    await breakReward(width)
    await trash(width)
    await grid(width)
    await aircheck(width)
    console.log(width, 'payments resolved')
  }
} finally { await browser.close() }
