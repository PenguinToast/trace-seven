// Play successive turn starts on the same two animated tables. A shortcut
// specifies an order, never the answer to a question a card asks.
import assert from 'node:assert/strict'
import { counters, credit, owns, remotes, rezzed, start, turnStart } from './nativeTable.mjs'
import { browser, runTable } from './runTable.mjs'

const button = (seat, name) => seat.p.getByRole('button', { name })
const resolve = seat => seat.click(button(seat, /^Use shown order$/))

// Real intervening turns preserve the prior order and age every bank.
function end(g) {
  for (let i = 0; i < 10; i++) {
    const choice = g.pick(a => a.kind === 'credit' || a.kind === 'end-turn')
    if (choice.kind === 'end-turn') return
  }
  throw Error('Turn did not end')
}

async function campaigns(width) {
  const g = turnStart('corp', {
    corp: { credits: 3, deck: Array(8).fill('hedge_fund') },
    runner: { hand: Array(3).fill('sure_gamble') },
    servers: remotes([
      { ...counters('clearinghouse', 'advancement', 1), rezzed: true },
      { ...credit('nico_campaign', 9), rezzed: true }, rezzed('csr_campaign'),
      rezzed('refuge_campaign'), ...Array(3).fill({ ...counters('ubiquitous_vig', 'advancement', 2), rezzed: true }),
    ]),
  })
  const [nico] = g.server('remote2').root
  const table = await runTable(g, width)
  const {corp, runner} = table
  const p = corp.p
  const rows = p.locator('.triggerOrder li')
  try {
    assert.equal(await rows.count(), 7)
    const csr = button(corp, /^Move CSR Campaign /)
    if (width === 1440) await csr.press('Home')
    else {
      await corp.press(csr)
      await corp.press(rows.first().locator('.triggerNumber'))
    }
    assert.match(await rows.first().innerText(), /CSR Campaign/)
    const campaign = button(corp, /^Move Nico Campaign /)
    if (width === 1440) {
      await campaign.hover()
      const target = await rows.nth(1).locator('.triggerNumber').boundingBox()
      await p.mouse.down()
      await p.mouse.move(target.x + 8, target.y + 8, {steps: 4})
      await p.mouse.up()
    } else {
      await corp.press(campaign)
      await corp.press(rows.nth(1).locator('.triggerNumber'))
    }
    assert.match(await rows.nth(1).innerText(), /Nico Campaign/)
    await resolve(corp)
    assert.equal(corp.view().reaction.queued[0].uid, nico.uid)
    assert.equal(runner.view().reaction?.queued, undefined)
    assert.match(await p.locator('.task').innerText(), /Next · Nico Campaign/)
    await corp.pick(a => a.answer === false)
    await corp.pick(a => a.answer === false)
    assert.equal(g.server('remote2').root[0].counters.credit, 6)
    assert.equal(g.corp.hand.length, 1)
    end(g)
    end(g)
    await table.show()
    await corp.click(button(corp, 'Repeat last order'))
    assert.equal(g.corp.hand.length, 1)
    await corp.pick(a => a.answer === true)
    await corp.pick(a => a.answer === false)
    assert.equal(g.corp.hand.length, 3)
    assert.equal(g.server('remote2').root[0].counters.credit, 3)
    end(g)
    end(g)
    await table.show()
    assert.equal(await button(corp, 'Repeat last order').count(), 0)
    assert.match(await p.locator('.triggerOrder').innerText(), /1 changed/)
    assert.match(await rows.nth(1).innerText(), /\+3₡ · Trash this card · Draw 1 card/)
    await resolve(corp)
    await corp.click(button(corp, 'Stop order'))
    await corp.pick(a => a.answer === false)
    await corp.click(p.locator('.face[data-uid="' + nico.uid + '"]'))
    assert(owns(g.corp.discard, nico))
    await corp.pick(a => a.id === 'clearinghouse')
    await corp.pick(a => a.answer === false)
    if (await p.locator('[data-collect]').count()) await corp.click('[data-collect]')
    assert.equal(g.corp.hand.length, 5)
    assert.equal(corp.view().phase, 'action')
  } finally { await table.close() }
}

async function firstDraw(width) {
  const g = start({
    clicks: 0, flags: { accessed: 1 }, rig: ['rezeki', 'the_class_act'],
    runner: { identity: 'hoshiko_shiro_untold_protagonist', credits: 0, deck: ['cleaver', 'sure_gamble'] },
  })
  end(g)
  end(g)
  const table = await runTable(g, width)
  const {corp, runner} = table
  try {
    await resolve(runner)
    const picker = runner.p.locator('dialog[open]')
    assert.match(await picker.innerText(), /Next · Rezeki/)
    assert.doesNotMatch(await corp.p.locator('.task').innerText(), /Cleaver|Stop order/)
    await runner.click(picker.getByRole('button', {name:'Stop order'}))
    assert.match(await picker.innerText(), /Pending · Rezeki/)
    await runner.pick(a => a.id === 'cleaver')
    assert.deepEqual(g.runner.hand.map(f => f.id), ['sure_gamble'])
    assert.equal(g.runner.credits, 2)
    g.pick(a => a.kind === 'draw')
    assert.equal(g.runner.hand.at(-1).id, 'cleaver')
  } finally { await table.close() }
}

try {
  for (const width of [1440, 390, 568]) {
    await campaigns(width)
    await firstDraw(width)
    console.log('Turn order sequences passed at width', width)
  }
} finally { await browser.close() }
