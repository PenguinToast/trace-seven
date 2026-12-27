// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { hidden, owns, power, raid, rezzed, virus } from './nativeTable.mjs'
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
  const g = raid('rd', {
    servers: [{ id: 'rd', ice: ['palisade'] }], rig: [virus('leech', 2), 'rising_tide'], runner: { credits: 1 },
  })
  const t = await runTable(g, width)
  const { runner } = t
  try {
    const p = runner.p
    const leech = p.locator('.abilityUse').filter({ hasText: 'Leech' })
    const breaker = p.locator('.abilityUse').filter({ hasText: 'Rising Tide' })
    assert.equal(await breaker.getAttribute('aria-disabled'), 'true')
    await useInPlace(runner, leech)
    assert.equal(g.rig[0].counters.virus, 1)
    assert(await breaker.getAttribute('data-action'))
    await runner.click(breaker)
    assert.equal(g.runner.credits, 0)
  } finally { await t.close() }
}

async function fundBreaker(width) {
  const g = raid('rd', {
    servers: [{ id: 'rd', ice: ['whitespace'] }], rig: [power('coalescence', 1), 'hyperbaric'], runner: { credits: 0 },
  })
  const t = await runTable(g, width)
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
  const g = raid('remote1', {
    servers: [{ id: 'remote1', ...(toll ? { root: [rezzed('manegarm_skunkworks')] } : { ice: ['palisade'] }) }],
    rig: toll ? [] : ['unity'], clicks: 2, runner: { credits: 3 },
  })
  const t = await runTable(g, width)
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
      assert.ok(!g.ice.subs[0].fired)
    }
    assert.ok(g.run)
    await runner.pick(toll ? a => a.mode === 'end' : pass)
    assert.equal(g.run, undefined)
    assert.equal(g.runner.credits, 3)
    assert(!runner.view().events.some(e => e.kind === 'successfulRun'))
  } finally { await t.close() }
}

async function installBeforeRez(width) {
  const g = raid('remote1', {
    servers: [{ id: 'remote1', ice: [hidden('palisade')], root: ['offworld_office'] }],
    rig: ['cleaver', 'unity', 'buffer_drive', 'simulchip'], runner: { discard: ['saci'] },
  })
  const { ice: [ice], root: [agenda] } = g.server('remote1')
  const saci = g.runner.discard[0]
  const t = await runTable(g, width)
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
    const attached = () => owns(g.server('remote1').ice[0].hosted ?? [], saci)
    if (!attached()) await runner.pick(a => a.card === ice.uid)
    assert(attached())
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
    assert(owns(g.runner.scored, agenda))
  } finally { await t.close() }
}

async function searchDuringEncounter(width) {
  const g = raid('rd', {
    servers: [{ id: 'rd', ice: [hidden('palisade')] }], rig: ['self_modifying_code', virus('leech', 1)],
    runner: { credits: 7, deck: ['cleaver', 'unity'] }, corp: { deck: ['bellona'] },
  })
  const ice = g.server('rd').ice[0], [code] = g.rig
  const t = await runTable(g, width)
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
    assert.equal(g.rig[1].counters.virus, 1)
    assert(owns(g.rig, code))
    await runner.click(use)
    assert(owns(g.runner.discard, code))
    assert.equal(g.runner.credits, 5)
    const picker = runner.p.locator('dialog[open]')
    assert.match(await picker.innerText(), /Palisade/i)
    assert.match(await picker.innerText(), /fracter/i)
    assert.doesNotMatch(await stopText(corp), /Cleaver|Unity/)
    const breaker = runner.view().actions.find(a => a.id === 'cleaver')
    await chooseNext(runner, a => a.card === breaker.card)
    assert(g.rig.some(f => f.id === 'cleaver'))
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
  const g = raid('remote1', {
    servers: [{ id: 'remote1', root: ['offworld_office', rezzed('adrian_seis')] }],
  })
  const [agenda, upgrade] = g.server('remote1').root
  const t = await runTable(g, width)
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
    assert.equal(owns(g.runner.scored, agenda), !bid)
  } finally { await t.close() }
}

async function payDuringBreach(width) {
  const g = raid('rd', {
    rig: ['gourmand', 'r_d_interface', 'r_d_interface'], runner: { credits: 5 },
    corp: { deck: ['nico_campaign', 'bellona', 'bellona'] },
  })
  const [gourmand] = g.rig
  const t = await runTable(g, width)
  const {runner, corp} = t
  try {
    await runner.pick(pass)
    assert.doesNotMatch(await stopText(corp), /Nico Campaign/i)
    const grip = g.runner.hand.length
    await chooseNext(runner, a => a.accessUid === gourmand.uid)
    assert(g.corp.discard.some(f => f.id === 'nico_campaign'))
    assert(owns(g.runner.discard, gourmand))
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
    assert.equal(g.corp.deck, 1)
    assert.deepEqual(g.runner.scored.map(f => f.id), ['bellona'])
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
