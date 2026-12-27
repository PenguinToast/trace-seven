// Follow the actual projected choices on both tables, including a nested
// host, an ice attachment, and a facedown card only its owner can read.
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { hidden, owns, rezzed, start, virus } from './nativeTable.mjs'
import { browser, runTable } from './runTable.mjs'

const fan = seat => seat.p.locator('.hostFan')
const face = p => '.face[data-uid="' + p.uid + '"]'
const tab = p => face(p) + ' ~ .hostTab'
const hosted = (seat, p) => fan(seat).locator(face(p))
const use = (seat, p) => seat.pick(a => a.card === p.uid)
const close = seat => seat.p.keyboard.press('Escape')
async function table(g, width, play) {
  const seats = await runTable(g, width)
  for (const seat of [seats.corp, seats.runner]) seat.p.setDefaultTimeout(5000)
  try { await play(seats) } finally { await seats.close() }
}

async function nest(width) {
  const g = start({ rig: ['hackerspace'], runner: {
    hand: ['dr_nuka_vrolyck', 'asmund_pudlat'],
    deck: ['botulus', 'fermenter', ...Array(8).fill('sure_gamble')],
  } })
  const [space] = g.rig, [doctor, stash] = g.runner.hand
  const hostedOnSpace = () => g.rig[0].hosted
  await table(g, width, async ({runner, corp}) => {
    const credits = g.runner.credits
    await use(runner, doctor)
    assert.match(await runner.p.locator('.task').innerText(), /Install separately · 1/)
    await use(runner, space)
    assert.equal(g.runner.credits, credits)
    assert(owns(hostedOnSpace(), doctor))
    await use(runner, stash)
    await use(runner, space)
    await runner.pick(a => a.id === 'botulus')
    assert.match(await runner.p.locator('dialog[open]').innerText(), /Already chosen · Botulus/)
    await runner.pick(a => a.id === 'fermenter')
    const bug = hostedOnSpace().find(f => f.uid === stash.uid).hosted.find(f => f.id === 'botulus')
    assert(bug)
    for (const seat of [corp, runner]) {
      await seat.press(tab(space))
      assert.match(await hosted(seat, bug).getAttribute('aria-description'), /On Asmund Pudlat.*Uninstalled/is)
      assert.equal((await seat.sent()).length, 0)
    }
    await close(corp)
    await runner.press(fan(runner).locator(face(doctor) + ' ~ .peek'))
    assert.match(await runner.p.locator('.task').innerText(), /on Hackerspace/i)
    assert.deepEqual(await runner.sent(), [])
    await use(runner, doctor)
    assert.equal(hostedOnSpace().find(f => f.uid === doctor.uid).counters.power, 1)
    // The last counter trashes this copy. Review the cost again from
    // the still-open fan, then check that only the doctor disappears.
    await runner.press(hosted(runner, doctor))
    assert.match(await runner.p.locator('.task').innerText(), /Trashed when empty/i)
    await use(runner, doctor)
    assert(owns(g.runner.discard, doctor))
    assert.equal(g.runner.hand.length, 6)
    assert(owns(hostedOnSpace(), stash))
    assert.equal(await hosted(runner, doctor).count(), 0)
    assert(await hosted(runner, stash).isVisible())
  })
}

async function facedown(width) {
  const g = start({ runner: { hand: ['read_write_share', 'cleaver'] } })
  const [reader, secret] = g.runner.hand
  await table(g, width, async ({runner, corp}) => {
    await use(runner, reader)
    await use(runner, secret)
    assert(owns(g.rig[0].hosted, secret))
    assert.equal(g.runner.hand.length, 1)
    assert.ok(!JSON.stringify(corp.view()).includes('cleaver'))
    await corp.press(tab(reader))
    assert.doesNotMatch(await fan(corp).innerText(), /Cleaver/)
    assert.equal(await fan(corp).locator('.cardback[data-side=runner]').count(), 1)
    await close(corp)
    await runner.press(tab(reader))
    assert.match(await hosted(runner, secret).getAttribute('aria-label'), /Cleaver/i)
    assert.match(await hosted(runner, secret).getAttribute('aria-description'), /Uninstalled · Facedown/i)
    await close(runner)
    await use(runner, reader)
    assert.equal(g.runner.deck, 3)
    assert(owns(g.runner.discard, reader))
    assert.ok(!JSON.stringify(corp.view()).includes('cleaver'))
  })
}

async function corpHost(width) {
  const g = start({ side: 'corp', servers: [{ id: 'remote1', root: [
    { ...rezzed('full_immersion_recstudio'), hosted: ['hostile_takeover', 'pad_campaign'] },
  ] }] })
  const [host] = g.server('remote1').root, [agenda, asset] = host.hosted
  await table(g, width, async ({runner, corp}) => {
    const { credits, clicks } = g.corp
    for (const seat of [runner, corp]) await seat.press(tab(host))
    const hidden = fan(runner).locator('.cardback[data-side=corp]')
    assert.equal(await hidden.count(), 2)
    await corp.click(hosted(corp, agenda))
    // The projected fixture lacks the server's undo receipt for a
    // buffered repeat. Start a new press on the same open fan.
    await corp.p.waitForTimeout(400)
    await corp.click(hosted(corp, agenda))
    assert.equal(g.server('remote1').root[0].hosted[0].counters.advancement, 2)
    assert.equal(g.corp.clicks, clicks - 2)
    assert.equal(g.corp.credits, credits - 2)
    await corp.click(hosted(corp, asset))
    assert.ok(g.server('remote1').root[0].hosted.find(f => f.uid === asset.uid).rezzed)
    assert.equal(g.corp.credits, credits - 4)
    assert.equal(await hidden.count(), 1)
    assert.match(await hosted(runner, asset).getAttribute('aria-label'), /PAD Campaign/)
    assert.doesNotMatch(await fan(runner).innerHTML(), /hostile.takeover/i)
    assert(corp.view().actions.some(a => a.card === agenda.uid && a.kind === 'advance'))
    await corp.click(hosted(corp, agenda))
    assert(owns(g.corp.scored, agenda))
    assert.equal(g.corp.clicks, clicks - 2)
    assert.equal(await hidden.count(), 0)
  })
}

async function attach(width) {
  const g = start({ runner: { hand: ['botulus'] }, servers: [
    { id: 'hq', ice: ['palisade'] }, { id: 'rd', ice: [hidden('palisade')] },
  ] })
  const [bug] = g.runner.hand, [ice] = g.server('hq').ice
  await table(g, width, async ({runner, corp}) => {
    await use(runner, bug)
    await use(runner, ice)
    assert(owns(g.server('hq').ice[0].hosted, bug))
    for (const seat of [corp, runner]) {
      await seat.press(tab(ice))
      assert.match(await hosted(seat, bug).getAttribute('aria-label'), /Botulus/)
      assert.match(await hosted(seat, bug).getAttribute('aria-description'), /Installed/i)
      assert.equal(g.run, undefined)
      await close(seat)
    }
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    // One subroutine, one payment. The full offer covers the printed break.
    await runner.pick(a => a.card === bug.uid && a.dynamic === 'auto-pump-and-break')
    assert.equal((g.server('hq').ice[0].hosted[0].counters.virus ?? 0), 0)
    await runner.pick(a => a.kind === 'continue')
    assert(!g.run)
  })
}

// Two legal copies on one ice must keep their own counters and controls.
// The second break is no longer ambiguous once one copy is spent.
async function duplicates(width) {
  const g = start({ servers: [{ id: 'hq', ice: [
    { id: 'whitespace', hosted: [virus('botulus', 1), virus('botulus', 1)] },
  ] }] })
  const [ice] = g.server('hq').ice, [one, two] = ice.hosted
  const balance = card => g.ice.hosted.find(f => f.uid === card.uid).counters.virus ?? 0
  await table(g, width, async ({runner, corp}) => {
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    for (const seat of [runner, corp]) {
      await seat.press(tab(ice))
      for (const [card, label] of [[one, '#1'], [two, '#2']]) {
        const name = await hosted(seat, card).getAttribute('aria-label')
        assert.match(name, /Botulus/)
        assert(name.includes(label))
      }
      assert.equal(await fan(seat).locator('.face.available').count(), seat === runner ? 2 : 0)
    }
    await close(corp)
    await hosted(runner, two).click({ button: 'right' })
    const menu = runner.p.locator('dialog[open].cardQuickMenu')
    assert.match(await menu.getAttribute('aria-label'), /Botulus.*#2/)
    await runner.click(menu.getByRole('button', { name: /Break 1/i }))
    assert.equal(balance(two), 0)
    assert.equal(balance(one), 1)
    await runner.pick(a => a.kind === 'choice')
    assert(await fan(runner).isVisible())
    // With only one copy left, the card itself offers the full break.
    const remaining = hosted(runner, one)
    assert.match(await remaining.getAttribute('aria-label'), /#1/)
    assert.match(await remaining.innerText(), /Break all/i)
    assert.equal(await hosted(runner, two).locator('.token[data-stat="virus"]').innerText(), '0')
    await runner.click(remaining)
    assert.equal(balance(one), 0)
    assert.ok(g.ice.subs.every(s => s.broken))
  })
}

// Inspecting one copy must leave the encounter's subroutines reachable.
// Pick the second row so an unintended first or full break would fail.
async function selectedCopy(width) {
  const g = start({ servers: [{ id: 'hq', ice: [
    { id: 'whitespace', hosted: [virus('botulus', 1), virus('botulus', 1)] },
  ] }] })
  const [ice] = g.server('hq').ice, [one, two] = ice.hosted
  const balance = card => g.ice.hosted.find(f => f.uid === card.uid).counters.virus ?? 0
  await table(g, width, async ({runner}) => {
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    const credits = g.runner.credits
    await runner.press(tab(ice))
    const first = hosted(runner, one)
    const inspect = card => runner.press(fan(runner).locator(face(card) + ' ~ .peek'))
    await inspect(one)
    assert.equal(await first.getAttribute('aria-pressed'), 'true')
    const sub = runner.p.locator('.task .breakPicker button[data-sub="1"]')
    await runner.press(sub)
    // Switching to another eligible copy preserves the unpaid selection.
    for (const card of [two, one]) {
      await inspect(card)
      assert.equal(await hosted(runner, card).getAttribute('aria-pressed'), 'true')
      assert.equal(await sub.getAttribute('aria-pressed'), 'true')
      assert.match(await hosted(runner, card).getAttribute('aria-label'), /Break 1.*1 virus/i)
    }
    assert.deepEqual(await runner.sent(), [])
    await runner.press(first)
    const [move] = await runner.sent()
    assert.equal(runner.view().actions.find(a => a.key === move.key)?.card, one.uid)
    assert.deepEqual(move.plan.breakPlan, { ice: ice.uid, subs: [1] })
    await runner.update()
    assert.equal(g.runner.credits, credits)
    assert.equal(balance(one), 0)
    assert.equal(balance(two), 1)
    assert.deepEqual(g.ice.subs.map(s => !!s.broken), [false, true])
    assert(await fan(runner).isVisible())
  })
}

// The choice label and socket share a card, but only clicking the ice
// itself should commit a new selection. Both lists stay usable on a run.
async function linkedIce(width) {
  const g = start({
    active: 'corp', clicks: 1, runner: { hand: ['boomerang'] },
    servers: [
      { id: 'hq', ice: ['whitespace', { id: 'bran_1_0', hosted: [virus('botulus', 1), virus('botulus', 1)] }] },
      { id: 'remote1', root: ['trieste_model_bioroids'] },
      { id: 'remote2', root: ['trieste_model_bioroids'] },
    ],
  })
  const ice = g.server('hq').ice.find(f => f.id === 'bran_1_0')
  for (let i = 0; i < 2; i++) {
    g.pick(a => a.kind === 'rez')
    if (g.project('corp').actions.some(a => a.card === ice.uid)) g.pick(a => a.card === ice.uid)
  }
  g.pick(a => a.kind === 'credit')
  g.pick(a => a.kind === 'end-turn')
  const [boom] = g.runner.hand
  await table(g, width, async ({runner, corp}) => {
    await use(runner, boom)
    await use(runner, ice)
    assert.equal(runner.view().choices.filter(c => c.card === ice.uid).length, 3)
    // On a phone the run button can land on the previous ice pick.
    if (width < 600) await runner.p.waitForTimeout(400)
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    assert.equal(g.run.ice, ice.uid)
    for (const seat of [runner, corp]) {
      await seat.press(face(ice) + ' ~ .choiceBadge')
      const inspector = seat.p.locator('dialog[open] .choiceInspector')
      const links = await inspector.innerText()
      assert.match(links, /Boomerang/)
      assert.match(links, /Server 1/)
      assert.match(links, /Server 2/)
      await close(seat)
      await seat.press(tab(ice))
      assert.equal(await fan(seat).locator('.face').count(), 2)
      assert.deepEqual(await seat.sent(), [])
      await close(seat)
    }
    assert.ok(!runner.view().actions.some(a => a.card === boom.uid && a.breakQuote))
  })
}

async function returnToHQ(width) {
  const g = start({ side: 'corp', rig: [
    { id: 'detente', hosted: ['hedge_fund', 'palisade', 'seamless_launch'] },
  ] })
  const [tool] = g.project('corp').rig, present = tool.hosted
  await table(g, width, async ({runner, corp}) => {
    await corp.press(tab(tool))
    assert.match(await hosted(corp, present[0]).getAttribute('aria-label'), /Hedge Fund/)
    await close(corp)
    await use(corp, tool)
    for (const p of present.slice(0, 2))
      await corp.press(corp.p.locator('dialog .pickCard').filter({hasText: cards[p.id].title}))
    await corp.click(corp.p.locator('[data-commit-picks]:visible').last())
    assert.equal(g.corp.hand.length, 2)
    await runner.pick(a => a.answer === false)
    assert.deepEqual(g.project('corp').rig[0].hosted.map(f => f.uid), [present[2].uid])
  })
}

async function flipCopy(width) {
  const g = start({
    rig: ['matryoshka'], runner: { hand: ['matryoshka', 'matryoshka'] }, servers: [{ id: 'hq', ice: ['palisade'] }],
  })
  const [host] = g.rig
  await table(g, width, async ({runner, corp}) => {
    await use(runner, host)
    await use(runner, host)
    assert.equal(await runner.p.locator(tab(host)).innerText(), '2/2')
    await runner.pick(a => a.kind === 'run' && a.server === 'hq')
    await runner.pick(a => !!a.breakCount)
    for (const seat of [corp, runner]) {
      assert.equal(await seat.p.locator(tab(host)).innerText(), '1/2')
      await seat.press(tab(host))
      assert.equal(await fan(seat).locator('.cardart[data-facedown], .cardback').count(), 1)
      await close(seat)
    }
    assert(g.ice.subs[0].broken)
    await runner.pick(a => a.kind === 'continue')
    assert(!g.run)
  })
}

async function playFromHost(width) {
  const g = start({
    rig: ['paules_cafe', { id: 'bling', hosted: ['sure_gamble'] }], runner: { hand: ['cleaver'] },
  })
  const [cleaver] = g.runner.hand, [cafe, bling] = g.rig, [gamble] = bling.hosted
  await table(g, width, async ({runner}) => {
    const credits = g.runner.credits
    await runner.press(tab(bling))
    await runner.click(hosted(runner, gamble))
    assert(owns(g.runner.discard, gamble))
    assert.equal(g.runner.credits, credits + 4)
    await use(runner, cafe)
    assert(owns(g.rig[0].hosted, cleaver))
    const install = runner.view().actions.find(a => a.card === cafe.uid)
    assert.match(install.label, /Cleaver · 1₡ \+ 3₡/)
    await runner.press(tab(cafe))
    await runner.click(fan(runner).locator('.hostAction'))
    assert(owns(g.rig, cleaver))
    assert(!g.rig[0].hosted?.length)
    assert.equal(g.runner.credits, credits)
    assert.equal(await runner.p.locator(tab(cafe)).count(), 0)
    await fan(runner).waitFor({ state: 'hidden' })
  })
}

try {
  for (const width of [1440, 390, 568])
    for (const scenario of [flipCopy, playFromHost, nest, facedown, corpHost, attach, duplicates, selectedCopy, linkedIce, returnToHQ]) {
      await scenario(width)
      console.log(scenario.name, width)
    }
} finally { await browser.close() }
