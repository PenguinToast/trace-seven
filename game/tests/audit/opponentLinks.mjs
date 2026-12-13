import assert from 'node:assert/strict'
import { privateProfile } from '../../playerCard.ts'
import { replayLifetime, sweepReplays } from '../../server/replayRetention.ts'
import { session } from '../server/testServer.ts'
import { responsive, reachable } from './responsive.mjs'

responsive('Public opponents in recent games and match history', async ({ server, open, press, choose, touch, viewport, feature, t }) => {
  const name = 'Opponent' + 'W'.repeat(16)
  const owner = await server.peer('Owner'), opponent = await server.peer(name)
  t.after(() => { owner.ws.close(); opponent.ws.close() })
  const room = await owner.send('room', { format: 'starter', side: 'corp', private: true })
  await opponent.send('join', { room, side: 'runner' })
  for (const peer of [owner, opponent]) await peer.send('ready', { room, ready: true })
  const { match } = await owner.send('inspect', { room })
  const { move } = session(match)
  await move(owner, 'funding')
  await move(owner, 'keep')
  await move(opponent, 'keep')

  const page = await open('/history', owner)
  const card = page.locator('.playerCard')
  const row = page.locator('.matchRecord')
  const button = (root, name) => root.getByRole('button', { name, exact: true })
  const link = root => root.getByRole('link', { name: 'Player profile · @' + name })
  async function checkLayout(target) {
    if (feature === 'safe') await target.evaluate(el => el.scrollIntoView({ block: 'center' }))
    await reachable(target)
  }
  async function plain(root) {
    await root.getByText('@' + name, { exact: true }).waitFor()
    assert.equal(await root.getByRole('link').count(), 0)
  }
  async function follow(root, action = press) {
    const target = link(root)
    await checkLayout(target)
    const popup = page.waitForEvent('popup')
    await action(target)
    const visitor = await popup
    await visitor.locator('.pcName').waitFor()
    assert.equal(await visitor.locator('.pcName h1').innerText(), '@' + name)
    assert.doesNotMatch(await visitor.locator('.playerCard').innerText(), /@Owner/)
    return visitor
  }
  await plain(row)
  const privacy = { ...privateProfile, audience: 'public', multi: true, recent: true }
  await opponent.send('setPlayerPrivacy', { revision: 0, privacy })
  await page.reload()
  const active = await follow(row)
  await active.getByText('No completed games yet.').waitFor()
  await press(button(row, 'Resume'))
  await page.locator('.tablePage').waitFor()
  await move(opponent, 'concede')
  await page.goto(new URL('/profile', page.url()).href)
  const visitor = await follow(card)
  await visitor.locator('.pcResults').waitFor()
  assert.equal(await button(card, 'Result').count(), 0)
  // The toggle covers the rest of the row, including the date.
  const date = card.locator('.pcGame time')
  await checkLayout(date)
  const { x, y, width, height } = await date.boundingBox()
  if (touch) await page.touchscreen.tap(x + width / 2, y + height / 2)
  else await page.mouse.click(x + width / 2, y + height / 2)
  await button(card, 'Result').waitFor()
  await press(card.locator('.pcToggle'))
  await button(card, 'Result').waitFor({ state: 'hidden' })
  await press(card.locator('.pcToggle'))
  await button(card, 'Result').waitFor()
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(link(card))
    await page.setViewportSize(viewport)
  }
  await follow(card, choose)
  await press(button(card, 'Replay'))
  await page.getByRole('slider', { name: 'Replay move' }).waitFor()
  await page.goBack()
  await press(button(card, 'Match history'))
  assert.equal((await follow(row)).url(), visitor.url())
  await press(button(row, 'Result'))
  await page.locator('.tablePage').waitFor()
  await page.goBack()
  await link(row).waitFor()

  await sweepReplays(server.db, '', Date.now() + replayLifetime + 1000)
  await page.reload()
  await row.getByText('Replay expired').waitFor()
  await press(button(row, 'Result'))
  const dialog = page.getByRole('dialog', { name: 'Match result' })
  await follow(dialog)
  await press(button(dialog, 'Close'))

  await opponent.send('setPlayerPrivacy', { revision: 1, privacy: { ...privacy, audience: 'link' } })
  await visitor.reload()
  await visitor.getByText('Profile unavailable').waitFor()
  await page.reload()
  await plain(row)
  await page.goBack()
  await plain(card)
  await page.goForward()
  await plain(row)
  await opponent.send('setPlayerPrivacy', { revision: 2, privacy: privateProfile })
  await page.goBack()
  await plain(card)
  await press(button(card, 'Privacy'))
  await press(button(card, 'Public'))
  await checkLayout(card.getByText(/Recent games and Match history/))
  await press(button(card, 'Cancel'))
  const next = await owner.send('room', { format: 'starter', side: 'corp', private: false })
  await opponent.send('join', { room: next, side: 'runner' })
  await opponent.send('setPlayerPrivacy', { revision: 3, privacy })
  await page.goto(new URL('/multiplayer/' + next, page.url()).href)
  await follow(page)
})
