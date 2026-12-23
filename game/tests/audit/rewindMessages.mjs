// Run with TRACE7_SERVER set to the compiled Rust server. This walkthrough
// creates only private fixture rooms on disposable test schemas.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { session } from '../server/testServer.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { responsive, reachable } from './responsive.mjs'

const locales = ['en', ...translated]
let next = 0

responsive('Rewind a private draw from structured history', async ({ server, open, choose, press, t }) => {
  const locale = locales[next++ % locales.length]
  t.diagnostic(locale)
  const strings = language(locale, locale === 'en' ? undefined : JSON.parse(readFileSync('data/languages/' + locale + '.json')))
  const corp = await server.peer('north')
  const runner = await server.peer('south')
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, spectators: 'off' })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  assert(match)
  const { watch, move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  const before = await watch(corp)
  await move(corp, 'draw')
  const [c, r] = await Promise.all([corp, runner].map(peer => open('/match/' + match, peer, locale)))
  for (const page of [c, r])
    await page.locator(`html[lang="${locale}"] .task`).waitFor()
  const histories = await Promise.all([corp, runner].map(peer => peer.send('history', { match })))
  const [mine, theirs] = histories.map(({ history }) => history.at(-1))
  for (const p of [mine, theirs]) {
    assert(!('label' in p) && !('event' in p))
    assert(p.labelMessage)
  }
  assert(theirs.eventMessage)
  const draw = strings.translate(mine.labelMessage)
  const result = strings.translate(theirs.eventMessage.message)
  await press(c.locator('.historyTools button[aria-haspopup=dialog]'))
  const selected = c.locator('.rewindStep').last()
  await selected.waitFor()
  await reachable(selected)
  await press(selected)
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
