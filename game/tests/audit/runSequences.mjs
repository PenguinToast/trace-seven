// From game/ after building, using the same Chromium setup as browser.mjs.
import assert from 'node:assert/strict'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { browser, runTable } from './runTable.mjs'

const pass = a => a.kind === 'continue'
const stopText = s => s.p.locator('.task').innerText()
async function approach(g, server, width, extra = 0) {
  g.program = (function* () {
    yield* g.makeRun(server, undefined, { extra })
    yield* g.actionPhase('runner', g.runner)
  })()
  g.next()
  return runTable(g, width)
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
      assert.match(await stopText(runner), /Manegarm Skunkworks requires 2 clicks/i)
      assert.deepEqual(runner.view().actions.map(a => a.mode), ['end'])
    } else {
      assert.equal(runner.view().window, 'encounter-ice')
      assert.match(await stopText(runner), /No break right now/i)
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
    await runner.press(review)
    assert.deepEqual(await runner.sent(), [])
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
    await runner.pick(a => a.access === 'steal')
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
    await corp.pick(a => a.kind === 'rez' && a.card === ice.uid)
    if (runner.view().window === 'approach-ice') await runner.pick(pass)
    assert.match(await stopText(runner), /No break right now/i)
    await runner.press(runner.p.locator('.windowTools button').filter({hasText: 'Self-modifying Code'}))
    assert.deepEqual(await runner.sent(), [])
    assert.equal(leech.counters.virus, 1)
    assert.equal(code.zone, 'installed')
    await runner.pick(a => a.card === code.uid)
    assert.equal(code.zone, 'discard')
    assert.equal(g.runner.credits, 5)
    const picker = runner.p.locator('dialog[open]')
    assert.match(await picker.innerText(), /Palisade/i)
    assert.match(await picker.innerText(), /fracter/i)
    assert.doesNotMatch(await stopText(corp), /Cleaver|Unity/)
    await runner.pick(a => a.card === breaker.uid)
    assert.equal(breaker.zone, 'installed')
    assert.equal(g.runner.credits, 2)
    assert.doesNotMatch(await stopText(runner), /No break right now/i)
    await runner.pick(a => a.dynamic === 'auto-pump-and-break')
    assert.equal(g.runner.credits, 1)
    await runner.pick(pass)
    assert.equal(runner.view().focus.id, 'bellona')
    assert.doesNotMatch(await stopText(corp), /Bellona/)
    await runner.pick(a => a.access === 'leave')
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
    await runner.pick(a => a.access === (bid ? 'leave' : 'steal'))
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
    await runner.pick(a => a.accessUid === gourmand.uid)
    assert(g.corp.discard.includes(asset))
    assert(g.runner.discard.includes(gourmand))
    assert.equal(g.runner.hand.length, grip + 1)
    assert.match(await runner.p.locator('.task .accessReceipt').innerText(), /Gourmand/i)
    // Decline the first costly steal. A consecutive copy is another access.
    assert.doesNotMatch(await stopText(corp), /Bellona/i)
    await runner.pick(a => a.access === 'leave')
    assert.equal(g.runner.credits, 5)
    assert.match(await stopText(runner), /access 3 of 3/i)
    assert.match(await runner.p.locator('.task .accessReceipt').innerText(), /Left in R&D/i)
    assert.doesNotMatch(await stopText(corp), /Bellona/i)
    assert.equal(runner.view().actions.find(a => a.access === 'steal').poolAfter, 0)
    await runner.pick(a => a.access === 'steal')
    assert.equal(g.run, undefined)
    assert.equal(g.corp.deck[0], decline)
    assert(g.runner.scored.includes(steal))
    assert.equal(g.runner.credits, 0)
  } finally { await t.close() }
}

try {
  for (const width of [390, 568, 1440]) {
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
