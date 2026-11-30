// Play successive turn starts on the same two animated tables. A shortcut
// specifies an order, never the answer to a question a card asks.
import assert from 'node:assert/strict'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const button = (seat, name) => seat.p.getByRole('button', { name })
const resolve = seat => seat.click(button(seat, /^Resolve \d+ in order$/))

async function campaigns(width) {
  const g = fixture()
  g.active = 'corp'
  const nico = rez(g, 'nico_campaign', 'new')
  rez(g, 'csr_campaign', 'new')
  const damage = rez(g, 'bladderwort', 'new')
  const leaving = rez(g, 'refuge_campaign', 'new')
  for (let i = 0; i < 3; i++) {
    rez(g, 'ubiquitous_vig', 'new').counters.advancement = 2
    add(g, 'sure_gamble')
  }
  g.program = (function* () {
    for (let n = 1; n <= 3; n++) {
      g.turn = n
      g.corp.credits = 3
      if (n === 3) {
        leaving.rezzed = false
        rez(g, 'refuge_campaign', 'new')
      }
      yield* g.emit('turnStart')
    }
    yield* g.actionPhase('corp', g.corp)
  })()
  g.next()
  const table = await runTable(g, width)
  const {corp, runner} = table
  const p = corp.p
  const edit = () => corp.press(button(corp, 'Edit order'))
  const rows = p.locator('.orderEditor li')
  try {
    await edit()
    assert.equal(await rows.count(), 7)
    const csr = button(corp, /^Move CSR Campaign .* up/)
    if (width === 1440) await csr.press('Home')
    else await corp.press(csr)
    assert.match(await rows.first().innerText(), /CSR Campaign/)
    const bladderwort = button(corp, /^Move Bladderwort .* up/)
    if (width === 1440) {
      const target = await rows.nth(1).locator('.triggerNumber').boundingBox()
      const handle = rows.nth(2).locator('.triggerNumber')
      await handle.hover()
      await p.mouse.down()
      await p.mouse.move(target.x + 8, target.y + 8, {steps: 4})
      await p.mouse.up()
    } else await corp.press(bladderwort)
    assert.match(await rows.nth(1).innerText(), /Bladderwort/)
    await resolve(corp)
    assert.equal(corp.view().reaction.queued[0].uid, damage.uid)
    assert.equal(runner.view().reaction?.queued, undefined)
    assert.match(await p.locator('.task').innerText(), /Next · Bladderwort/)
    await corp.pick(a => a.answer === false)
    assert.equal(g.runner.hand.length, 2)
    assert.equal(nico.counters.credit, 6)
    await corp.click(button(corp, 'Repeat last order'))
    assert.equal(g.corp.hand.length, 0)
    await corp.pick(a => a.answer === true)
    assert.equal(g.runner.hand.length, 1)
    assert.equal(g.corp.hand.length, 1)
    assert.equal(nico.counters.credit, 3)
    assert.equal(await button(corp, 'Repeat last order').count(), 0)
    await corp.press(button(corp, 'Review order'))
    assert.match(await p.locator('.orderEditor').innerText(), /1 new · 1 changed · 1 no longer pending/)
    assert.match(await rows.nth(2).innerText(), /trash Nico and draw 1/)
    await resolve(corp)
    await corp.click(button(corp, 'Stop order'))
    await corp.pick(a => a.answer === false)
    await corp.click(p.locator('.face[data-uid="' + nico.uid + '"]'))
    assert.equal(nico.zone, 'discard')
    assert.equal(g.corp.hand.length, 2)
    assert.equal(g.runner.hand.length, 1) // Taking Nico first prevents the damage.
    assert.equal(corp.view().phase, 'action')
  } finally { await table.close() }
}

async function firstDraw(width) {
  const g = fixture(undefined, 'hoshiko_shiro_untold_protagonist')
  put(g, 'rezeki')
  put(g, 'the_class_act')
  g.runner.identity.marks.face = 1
  g.runner.credits = 0
  const bottom = add(g, 'cleaver', 'deck')
  g.program = (function* () {
    yield* g.emit('turnStart')
    yield* g.actionPhase('runner', g.runner)
  })()
  g.next()
  const table = await runTable(g, width)
  const {corp, runner} = table
  try {
    await runner.press(button(runner, 'Edit order'))
    await resolve(runner)
    const picker = runner.p.locator('dialog[open]')
    assert.match(await picker.innerText(), /Next · Rezeki/)
    assert.doesNotMatch(await corp.p.locator('.task').innerText(), /Cleaver|Stop order/)
    await runner.click(picker.getByRole('button', {name:'Stop order'}))
    assert.match(await picker.innerText(), /Pending · Rezeki/)
    await runner.pick(a => a.card === bottom.uid)
    assert.equal(g.runner.deck.at(-1), bottom)
    assert.equal(g.runner.credits, 1)
  } finally { await table.close() }
}

try {
  for (const width of [1440, 390, 568]) {
    await campaigns(width)
    await firstDraw(width)
    console.log('Turn order sequences passed at width', width)
  }
} finally { await browser.close() }
