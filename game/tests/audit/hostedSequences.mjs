// Follow the actual projected choices on both tables, including a nested
// host, an ice attachment, and a facedown card only its owner can read.
import assert from 'node:assert/strict'
import { add, fixture, next, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const tray = seat => seat.p.locator('dialog[open] .hostedTray')
const face = p => '.face[data-uid="' + p.uid + '"]'
const tab = p => face(p) + ' ~ .hostTab'
const use = (seat, p) => seat.pick(a => a.card === p.uid)
const close = seat => seat.p.keyboard.press('Escape')
async function table(g, width, play) {
  g.program = g.actionPhase(g.active, g[g.active])
  g.next()
  const seats = await runTable(g, width)
  try { await play(seats) } finally { await seats.close() }
}

async function nest(width) {
  const g = fixture(), space = put(g, 'hackerspace')
  const doctor = add(g, 'dr_nuka_vrolyck'), stash = add(g, 'asmund_pudlat')
  const bug = add(g, 'botulus', 'deck'), virus = add(g, 'fermenter', 'deck')
  await table(g, width, async ({runner, corp}) => {
    const credits = g.runner.credits
    await use(runner, doctor)
    assert.match(await runner.p.locator('.task').innerText(), /Install separately · 1/)
    await use(runner, space)
    assert.equal(g.runner.credits, credits)
    assert.equal(doctor.host, space)
    await use(runner, stash)
    await use(runner, space)
    await use(runner, bug)
    assert.match(await runner.p.locator('dialog[open]').innerText(), /Already chosen · Botulus/)
    await use(runner, virus)
    assert.equal(bug.host, stash)
    for (const seat of [corp, runner]) {
      await seat.press(tab(space))
      assert.match(await tray(seat).innerText(), /Botulus\s+On Asmund Pudlat\s+Uninstalled/i)
      assert.equal((await seat.sent()).length, 0)
    }
    await close(corp)
    // On a phone the center of this row can land on the host tab's
    // previous tap. Tap the artwork to make a separate selection.
    await runner.press(tray(runner).locator(face(doctor) + ' .cardart'))
    assert.match(await runner.p.locator('.task').innerText(), /on Hackerspace/i)
    await use(runner, doctor)
    assert.equal(doctor.counters.power, 1)
    await use(runner, doctor)
    assert.equal(doctor.zone, 'discard')
    assert.equal(g.runner.hand.length, 6)
    assert.equal(stash.host, space)
  })
}

async function facedown(width) {
  const g = fixture(), reader = add(g, 'read_write_share'), secret = add(g, 'cleaver')
  await table(g, width, async ({runner, corp}) => {
    await use(runner, reader)
    await use(runner, secret)
    assert.equal(secret.host, reader)
    assert.equal(g.runner.hand.length, 1)
    assert.ok(!JSON.stringify(corp.view()).includes('cleaver'))
    await corp.press(tab(reader))
    assert.doesNotMatch(await tray(corp).innerText(), /Cleaver/)
    assert.equal(await tray(corp).locator('.cardback').count(), 1)
    await close(corp)
    await runner.press(tab(reader))
    assert.match(await tray(runner).innerText(), /Cleaver\s+Uninstalled · Facedown/i)
    await close(runner)
    await use(runner, reader)
    assert.equal(secret.zone, 'deck')
    assert.equal(reader.zone, 'discard')
    assert.ok(!JSON.stringify(corp.view()).includes('cleaver'))
  })
}

async function attach(width) {
  const g = fixture(), ice = rez(g, 'palisade')
  put(g, 'palisade', 'rd')
  const bug = add(g, 'botulus')
  await table(g, width, async ({runner, corp}) => {
    await use(runner, bug)
    await use(runner, ice)
    assert.equal(bug.host, ice)
    for (const seat of [corp, runner]) {
      await seat.press(tab(ice))
      assert.match(await tray(seat).innerText(), /Botulus\s+Installed/i)
      assert.equal(g.run, undefined)
      await close(seat)
    }
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    // One subroutine, one payment. The full offer covers the printed break.
    await runner.pick(a => a.card === bug.uid && a.dynamic === 'auto-pump-and-break')
    assert.equal(bug.counters.virus, 0)
    await runner.pick(a => a.kind === 'continue')
    assert.ok(g.flags.success)
  })
}

// Two legal copies on one ice must keep their own counters and controls.
// The second break is no longer ambiguous once one copy is spent.
async function duplicates(width) {
  const g = fixture(), ice = rez(g, 'whitespace')
  const one = put(g, 'botulus'), two = put(g, 'botulus')
  await table(g, width, async ({runner, corp}) => {
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    for (const seat of [runner, corp]) {
      await seat.press(tab(ice))
      for (const [card, label] of [[one, '#1'], [two, '#2']]) {
        const row = tray(seat).locator(face(card))
        assert.match(await row.innerText(), /Botulus/)
        assert.equal(await row.locator('.abilityCopy').innerText(), label)
      }
      assert.equal(await tray(seat).locator('.hostAction').count(), seat === runner ? 2 : 0)
    }
    await close(corp)
    await runner.click(tray(runner).getByRole('button', {name: /Botulus #2 · Break/i}))
    assert.equal(two.counters.virus, 0)
    assert.equal(one.counters.virus, 1)
    await runner.pick(a => a.kind === 'choice')
    await runner.press(tab(ice))
    // With only one copy left, the card itself offers the full break.
    const remaining = tray(runner).locator(face(one))
    assert.equal(await remaining.locator('.abilityCopy').innerText(), '#1')
    assert.match(await remaining.innerText(), /Break all/i)
    assert.equal(await tray(runner).locator(face(two) + ' [data-stat="virus"]').innerText(), '0')
    await runner.click(remaining)
    assert.equal(one.counters.virus, 0)
    assert.ok(g.run.subs.every(s => s.broken))
  })
}

// The choice label and socket share a card, but only clicking the ice
// itself should commit a new selection. Both lists stay usable on a run.
async function linkedIce(width) {
  const g = fixture()
  rez(g, 'whitespace')
  const ice = rez(g, 'bran_1_0')
  const choose = d => {
    const i = d.options.findIndex(o => o.card === ice.uid)
    return i < 0 ? next(d) : i
  }
  for (let i = 0; i < 2; i++) {
    rez(g, 'trieste_model_bioroids', 'new', choose)
    put(g, 'botulus', undefined, choose)
  }
  const boom = add(g, 'boomerang')
  await table(g, width, async ({runner, corp}) => {
    await use(runner, boom)
    await use(runner, ice)
    assert.equal(runner.view().choices.filter(c => c.card === ice.uid).length, 3)
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    assert.equal(g.run.ice, ice)
    for (const seat of [runner, corp]) {
      await seat.press(face(ice) + ' ~ .choiceBadge')
      const inspector = seat.p.locator('dialog[open] .choiceInspector')
      const links = await inspector.innerText()
      assert.match(links, /Boomerang/)
      assert.match(links, /Server 1/)
      assert.match(links, /Server 2/)
      await close(seat)
      await seat.press(tab(ice))
      assert.equal(await tray(seat).locator('.face').count(), 2)
      assert.deepEqual(await seat.sent(), [])
      await close(seat)
    }
    assert.ok(!runner.view().actions.some(a => a.card === boom.uid && a.breakQuote))
  })
}

async function returnToHQ(width) {
  const g = fixture(), tool = put(g, 'detente')
  const present = ['hedge_fund', 'palisade', 'seamless_launch'].map(id => add(g, id))
  for (const p of present) g.host(tool, p)
  g.active = 'corp'
  await table(g, width, async ({runner, corp}) => {
    await corp.press(tab(tool))
    assert.match(await tray(corp).innerText(), /Hedge Fund/)
    await close(corp)
    await use(corp, tool)
    for (const p of present.slice(0, 2))
      await corp.press(corp.p.locator('dialog .pickCard').filter({hasText: p.card.title}))
    await corp.click(corp.p.locator('[data-commit-picks]:visible').last())
    assert.equal(g.corp.hand.length, 2)
    await runner.pick(a => a.answer === false)
    assert.deepEqual(g.hosted(tool), [present[2]])
  })
}

async function flipCopy(width) {
  const g = fixture(), host = put(g, 'matryoshka')
  add(g, 'matryoshka')
  add(g, 'matryoshka')
  rez(g, 'palisade', 'hq')
  await table(g, width, async ({runner, corp}) => {
    await use(runner, host)
    await use(runner, host)
    assert.equal(await runner.p.locator(tab(host)).innerText(), '2/2')
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    await runner.pick(a => !!a.breakCount)
    for (const seat of [corp, runner]) {
      assert.equal(await seat.p.locator(tab(host)).innerText(), '1/2')
      await seat.press(tab(host))
      assert.match(await tray(seat).innerText(), /Facedown/i)
      await close(seat)
    }
    assert(g.run.subs[0].broken)
    await runner.pick(a => a.kind === 'continue')
    assert.ok(g.flags.success)
  })
}

async function playFromHost(width) {
  const g = fixture(), cafe = put(g, 'paules_cafe')
  const cleaver = add(g, 'cleaver')
  const bling = put(g, 'bling')
  const [gamble] = g.hosted(bling)
  await table(g, width, async ({runner}) => {
    const credits = g.runner.credits
    await runner.press(tab(bling))
    await runner.click(tray(runner).locator(face(gamble)))
    assert.equal(gamble.zone, 'discard')
    assert.equal(g.runner.credits, credits + 4)
    await use(runner, cafe)
    assert.equal(cleaver.host, cafe)
    assert.equal(cleaver.zone, 'hosted')
    const install = runner.view().actions.find(a => a.card === cafe.uid)
    assert.match(install.label, /Cleaver · 1₡ \+ 3₡/)
    // The same tile now installs instead of hosting. Start a fresh tap.
    if (width < 600) await runner.p.waitForTimeout(500)
    await use(runner, cafe)
    assert.equal(cleaver.zone, 'installed')
    assert.equal(cleaver.host, undefined)
    assert.equal(g.runner.credits, credits)
    assert.equal(await runner.p.locator(tab(cafe)).count(), 0)
  })
}

try {
  for (const width of [1440, 390, 568])
    for (const scenario of [flipCopy, playFromHost, nest, facedown, attach, duplicates, linkedIce, returnToHQ]) {
      await scenario(width)
      console.log(scenario.name, width)
    }
} finally { await browser.close() }
