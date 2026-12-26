// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const pass = a => a.kind === 'continue'
const stopText = async s => (await s.p.locator('.task, .progressDock').allInnerTexts()).join('\n')
async function reviewCard(runner, button) {
  await runner.press(button)
  assert.deepEqual(await runner.sent(), [])
  // A short phone can put the spending action exactly where Review was.
  // Give the next tap a separate gesture after the 350 ms repeat window.
  await runner.p.waitForTimeout(360)
}

// When a dialog opens or closes, the next paid choice can land under the
// last tap. These are deliberate gestures. runProgression covers bursts.
async function chooseNext(seat, test) {
  await seat.p.waitForTimeout(360)
  await seat.p.locator('.table[data-access-turn]').waitFor({ state: 'detached' })
  await seat.pick(test)
}

async function approach(g, server, width, extra = 0) {
  g.program = (function* () {
    yield* g.makeRun(server, undefined, { extra })
    yield* g.actionPhase('runner', g.runner)
  })()
  g.next()
  return runTable(g, width)
}

// Commands are re-signed each turn. Compare the original physical
// targets, including partially visible rows and separate inspect buttons.
async function useInPlace(runner, ability) {
  const { p } = runner
  await p.evaluate(() => document.fonts.ready.then(() => {}))
  await ability.scrollIntoViewIfNeeded()
  const targets = p.locator('.breakPicker :is(.subRow, .abilityUse, .abilityInspect)')
  const read = (elements, previous) => elements.map((el, i) => {
    const box = el.getBoundingClientRect()
    const inspect = el.matches('.abilityInspect')
    const name = inspect ? el.getAttribute('aria-label') : el.dataset.sub ?? el.querySelector('b').textContent
    const glyph = inspect && el.querySelector('svg')?.getBoundingClientRect()
    const hit = ([x, y]) => el.contains(document.elementFromPoint(x, y))
    const points = previous?.[i]?.points ?? [0.25, 0.5, 0.75].map(y =>
      [box.left + box.width / 2, box.top + box.height * y])
    return { name, visible: !!(box.width && box.height && (!inspect || glyph?.width && glyph.height)),
      points: points.filter(hit) }
  })
  const before = await targets.evaluateAll(read)
  assert(before.every(t => t.visible) && before.some(t => t.points.length))
  await runner.click(ability)
  await p.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  assert.deepEqual(await targets.evaluateAll(read, before), before)
}

async function weakenIce(width) {
  const g = fixture()
  const ice = rez(g, 'palisade', 'rd')
  const tool = put(g, 'leech')
  put(g, 'rising_tide')
  tool.counters.virus = 2
  g.runner.credits = 1
  const t = await approach(g, ice.server, width)
  const { runner } = t
  try {
    const p = runner.p
    const leech = p.locator('.abilityUse').filter({ hasText: 'Leech' })
    const breaker = p.locator('.abilityUse').filter({ hasText: 'Rising Tide' })
    assert.equal(await breaker.getAttribute('aria-disabled'), 'true')
    await useInPlace(runner, leech)
    assert.equal(tool.counters.virus, 1)
    assert(await breaker.getAttribute('data-action'))
    await runner.click(breaker)
    assert.equal(g.runner.credits, 0)
  } finally { await t.close() }
}

async function fundBreaker(width) {
  const g = fixture()
  rez(g, 'whitespace', 'rd')
  put(g, 'coalescence').counters.power = 1
  put(g, 'hyperbaric')
  g.runner.credits = 0
  const t = await approach(g, 'rd', width)
  const { runner } = t
  const ready = runner.p.locator('.breakPicker .abilityUse[data-action]')
  try {
    assert.equal(await ready.count(), 1)
    await useInPlace(runner, ready)
    assert.equal(await ready.count(), 2)
    const charge = runner.view().actions.find(a => a.dynamic === 'pump')
    await useInPlace(runner, runner.p.locator('.abilityUse[data-action="' + charge.key + '"]'))
    assert.equal(await ready.count(), 0)
  } finally { await t.close() }
}

// A legal pump is not a legal break. The Runner should see and accept
// the consequence before the encounter can end, even on a one-button stop.
async function blockedRun(width, toll) {
  const g = fixture()
  const blocker = rez(g, toll ? 'manegarm_skunkworks' : 'palisade', 'new')
  if (!toll) put(g, 'unity')
  g.runner.clicks = 1
  g.runner.credits = 3
  const t = await approach(g, blocker.server, width)
  const {runner} = t
  try {
    if (toll) {
      await runner.pick(pass)
      assert.match(await stopText(runner), /Manegarm Skunkworks.*2 clicks.*5₡/is)
      assert.deepEqual(runner.view().actions.filter(a => !pass(a)).map(a => a.mode), ['end'])
    } else {
      assert.equal(runner.view().window, 'encounter-ice')
      assert.equal(await runner.p.locator('.task button.subRow, .task [data-full-break]').count(), 0)
      assert.match(await stopText(runner), /Let Palisade end the run/i)
      assert.ok(!g.run.subs[0].fired)
    }
    assert.ok(!g.run.ended)
    await runner.pick(toll ? a => a.mode === 'end' : pass)
    assert.equal(g.run, undefined)
    assert.equal(g.runner.credits, 3)
    assert.ok(!g.flags.success)
  } finally { await t.close() }
}

async function installBeforeRez(width) {
  const g = fixture()
  const agenda = put(g, 'offworld_office', 'new')
  const ice = put(g, 'palisade', agenda.server)
  put(g, 'cleaver')
  put(g, 'unity')
  put(g, 'buffer_drive')
  put(g, 'simulchip')
  const saci = add(g, 'saci', 'discard')
  const t = await approach(g, agenda.server, width)
  const {runner, corp} = t
  try {
    // Buffer Drive is also legal. Only Simulchip caused this stop.
    const review = runner.p.locator('.windowPlay')
    assert.match(await review.innerText(), /Simulchip/i)
    await reviewCard(runner, review)
    await runner.pick(a => a.id === 'simulchip')
    await runner.pick(a => a.id === 'unity')
    assert.doesNotMatch(await runner.p.locator('dialog[open]').innerText(), /Palisade/)
    await runner.pick(a => a.id === 'saci')
    if (!saci.host) await runner.pick(a => a.card === ice.uid)
    assert.equal(saci.host, ice)
    const balance = g.runner.credits
    assert.doesNotMatch(await stopText(runner), /Palisade/)
    await corp.pick(a => a.kind === 'rez' && a.card === ice.uid)
    assert.equal(g.runner.credits, balance + 3)
    await runner.pick(a => a.dynamic === 'auto-pump-and-break')
    await runner.pick(pass)
    assert.equal(corp.view().window, 'approach-server')
    assert.doesNotMatch(await stopText(runner), /agenda|Offworld Office|No rez/i)
    await corp.pick(pass)
    assert.match(await stopText(corp), /Accessing Offworld Office/i)
    await chooseNext(runner, a => a.access === 'steal')
    assert.equal(g.run, undefined)
    assert(g.runner.scored.includes(agenda))
  } finally { await t.close() }
}

async function searchDuringEncounter(width) {
  const g = fixture()
  const ice = put(g, 'palisade', 'rd')
  const code = put(g, 'self_modifying_code')
  const leech = put(g, 'leech')
  leech.counters.virus = 1
  const breaker = add(g, 'cleaver', 'deck')
  add(g, 'unity', 'deck')
  add(g, 'bellona', 'deck')
  g.runner.credits = 7
  const t = await approach(g, 'rd', width)
  const {runner, corp} = t
  try {
    if (runner.view().actions.some(pass)) await runner.pick(pass)
    await corp.pick(a => a.kind === 'rez' && a.card === ice.uid)
    if (runner.view().window === 'approach-ice') await runner.pick(pass)
    assert.equal(await runner.p.locator('.task button.subRow, .task [data-full-break]').count(), 0)
    // The encounter picker pairs the printed ability with its inspector.
    // Inspect the installed copy without activating it or spending a virus.
    const use = runner.p.locator('.abilityUse[data-run-ability="' + code.uid + '"]')
    const offer = runner.p.locator('.breakPicker .abilityOffer').filter({ has: use })
    await runner.press(offer.locator('.abilityInspect'))
    const details = runner.p.locator('dialog[open]')
    assert.match(await details.innerText(), /Self-modifying Code/i)
    await runner.press(details.locator('.exit'))
    await details.waitFor({ state: 'hidden' })
    assert.deepEqual(await runner.sent(), [])
    assert.equal(g.runner.credits, 7)
    assert.equal(leech.counters.virus, 1)
    assert.equal(code.zone, 'installed')
    await runner.click(use)
    assert.equal(code.zone, 'discard')
    assert.equal(g.runner.credits, 5)
    const picker = runner.p.locator('dialog[open]')
    assert.match(await picker.innerText(), /Palisade/i)
    assert.match(await picker.innerText(), /fracter/i)
    assert.doesNotMatch(await stopText(corp), /Cleaver|Unity/)
    await chooseNext(runner, a => a.card === breaker.uid)
    assert.equal(breaker.zone, 'installed')
    assert.equal(g.runner.credits, 2)
    assert.ok(await runner.p.locator('.task [data-full-break]').count())
    await chooseNext(runner, a => a.dynamic === 'auto-pump-and-break')
    assert.equal(g.runner.credits, 1)
    await runner.pick(pass)
    assert.equal(runner.view().focus.id, 'bellona')
    assert.doesNotMatch(await stopText(corp), /Bellona/)
    await chooseNext(runner, a => a.access === 'leave')
    assert.equal(g.run, undefined)
    assert.equal(g.runner.scored.length, 0)
  } finally { await t.close() }
}

async function secretBids(width, bid) {
  const g = fixture()
  const agenda = put(g, 'offworld_office', 'new')
  const upgrade = rez(g, 'adrian_seis', agenda.server)
  const t = await approach(g, agenda.server, width)
  const {runner, corp} = t
  try {
    await runner.pick(pass)
    await corp.pick(pass)
    const balance = g.corp.credits
    await corp.pick(a => a.pickPurpose === 'psiBid' && a.mode === bid)
    assert.equal(g.corp.credits, balance)
    assert.doesNotMatch(await stopText(runner), /Offworld Office/i)
    assert.equal(await runner.p.locator('.psiResult').count(), 0)
    await runner.pick(a => a.pickPurpose === 'psiBid' && a.mode === 0)
    assert.equal(g.corp.credits, balance - bid)
    for (const seat of [corp, runner]) {
      const result = seat.p.locator('.psiResult')
      assert.match(await result.innerText(), bid ? /Access only Adrian Seis/ : /Skip Adrian Seis/)
    }
    assert.equal(runner.view().focus.id, bid ? upgrade.id : agenda.id)
    await chooseNext(runner, a => a.access === (bid ? 'leave' : 'steal'))
    assert.equal(g.run, undefined)
    assert.equal(g.runner.scored.includes(agenda), !bid)
  } finally { await t.close() }
}

async function payDuringBreach(width) {
  const g = fixture()
  const gourmand = put(g, 'gourmand')
  const steal = add(g, 'bellona', 'deck')
  const decline = add(g, 'bellona', 'deck')
  const asset = add(g, 'nico_campaign', 'deck')
  g.runner.credits = 5
  const t = await approach(g, 'rd', width, 2)
  const {runner, corp} = t
  try {
    await runner.pick(pass)
    assert.doesNotMatch(await stopText(corp), /Nico Campaign/i)
    const grip = g.runner.hand.length
    await chooseNext(runner, a => a.accessUid === gourmand.uid)
    assert(g.corp.discard.includes(asset))
    assert(g.runner.discard.includes(gourmand))
    assert.equal(g.runner.hand.length, grip + 1)
    assert.match(await runner.p.locator('.task .accessReceipt').innerText(), /Gourmand/i)
    // Decline the first costly steal. A consecutive copy is another access.
    assert.doesNotMatch(await stopText(corp), /Bellona/i)
    await chooseNext(runner, a => a.access === 'leave')
    assert.equal(g.runner.credits, 5)
    assert.match(await stopText(runner), /access 3 of 3/i)
    assert.match(await runner.p.locator('.task .accessReceipt').innerText(), /Left in R&D/i)
    assert.doesNotMatch(await stopText(corp), /Bellona/i)
    assert.equal(runner.view().actions.find(a => a.access === 'steal').poolAfter, 0)
    await chooseNext(runner, a => a.access === 'steal')
    assert.equal(g.run, undefined)
    assert.equal(g.corp.deck[0], decline)
    assert(g.runner.scored.includes(steal))
    assert.equal(g.runner.credits, 0)
  } finally { await t.close() }
}

try {
  for (const width of [390, 568, 1440]) {
    await weakenIce(width)
    await fundBreaker(width)
    await blockedRun(width, false)
    await blockedRun(width, true)
    await installBeforeRez(width)
    await searchDuringEncounter(width)
    await payDuringBreach(width)
    await secretBids(width, 0)
    await secretBids(width, 1)
    console.log(width, 'both seats resolved')
  }
} finally { await browser.close() }
