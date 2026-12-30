// Run with TRACE7_SERVER set to the compiled Rust server. This walkthrough
// creates only private fixture rooms on disposable test schemas.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { session } from '../server/testServer.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { wrapText } from './browserEdits.mjs'
import { responsive, reachable } from './responsive.mjs'

const locales = ['en', ...translated]
let next = 0

responsive('Rewind a private draw from structured history', async ({ server, open, choose, press, t }) => {
  const locale = locales[next++ % locales.length]
  t.diagnostic(locale)
  const strings = language(locale, locale === 'en' ? undefined : JSON.parse(readFileSync('data/languages/' + locale + '.json')))
  const corp = await server.peer('north')
  const runner = await server.peer('south')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, spectators: 'off' })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  assert(match)
  const { watch, move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  // Pause a real history reply while newer boards arrive on the same socket.
  const held = Promise.withResolvers()
  const reads = []
  const [c, r] = await Promise.all([
    open('/match/' + match, corp, locale, p => p.routeWebSocket('**/*', socket => {
      const upstream = socket.connectToServer()
      let delayed
      socket.onMessage(raw => {
        const frame = JSON.parse(raw)
        if (frame.op === 'history') {
          reads.push(performance.now())
          if (reads.length === 2) delayed = frame.id
        }
        upstream.send(raw)
      })
      upstream.onMessage(raw => {
        if (delayed && JSON.parse(raw).id === delayed) held.resolve(() => socket.send(raw))
        else socket.send(raw)
      })
    })),
    open('/match/' + match, runner, locale),
  ])
  for (const page of [c, r])
    await page.locator(`html[lang="${locale}"] .task`).waitFor()
  await press(c.locator('.historyTools button[aria-haspopup=dialog]'))
  const selected = c.locator('.rewindStep').last()
  await press(selected)
  const checked = c.locator('.rewindStep input:checked')
  assert.equal(await checked.count(), 1)
  const advance = async kind => {
    const revision = await move(corp, kind)
    await c.locator(`.table[data-revision="${revision}"]`).waitFor()
    assert.equal(await checked.count(), 0)
  }
  await advance('credit')
  const release = await held.promise
  await advance('credit')
  const before = await watch(corp)
  await advance('draw')
  assert.equal(reads.length, 2)
  release()
  const histories = await Promise.all([corp, runner].map(peer => peer.send('history', { match })))
  const [mine, theirs] = histories.map(({ history }) => history.at(-1))
  for (const p of [mine, theirs]) {
    assert(!('label' in p) && !('event' in p))
    assert(p.labelMessage)
  }
  assert(theirs.eventMessage)
  const draw = strings.translate(mine.labelMessage)
  const result = strings.translate(theirs.eventMessage.message)
  await selected.waitFor()
  assert.equal(reads.length, 3)
  // Two automatic reads must allow at least four seconds of budget refill.
  assert(reads[2] - reads[0] >= 4000)
  assert.equal(await c.locator('.rewindStep').count(), histories[0].history.length)
  assert.equal(await checked.count(), 0)
  const instructions = c.locator('.talk > p[role=status]')
  await instructions.evaluate(wrapText)
  const form = await instructions.elementHandle()
  await reachable(selected)
  await press(selected)
  assert(await form.evaluate(el => el.isConnected))
  assert.equal(await checked.count(), 1)
  assert((await selected.innerText()).includes(draw))
  const request = c.getByRole('button', { name: strings.t('Request rewind'), exact: true })
  await reachable(request)
  await choose(request)
  const proposal = r.locator('.proposal')
  await proposal.waitFor()
  const description = proposal.locator('[data-status=undo] .decisionTitle').first()
  await description.getByText(result, { exact: false }).waitFor()
  const accept = proposal.getByRole('button', { name: strings.t('Accept rewind'), exact: true })
  await reachable(accept)
  await choose(accept)
  await proposal.waitFor({ state: 'hidden' })
  const after = await watch(corp)
  assert.equal(after.step, before.step)
  assert.equal(after.view.corp.deck, before.view.corp.deck)
  assert.notEqual(after.brief.branch, before.brief.branch)
})
