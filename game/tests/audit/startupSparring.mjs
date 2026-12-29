import assert from 'node:assert/strict'
import { cards, factions } from '../../catalog.ts'
import { sparringSets } from '../../lists.ts'
import { reachable, responsive } from './responsive.mjs'

const decks = sparringSets.startup
const button = (root, name) => root.getByRole('button', { name, exact: true })
const source = 'Startup sparring'

responsive('Startup sparring in the workshop, Skirmish and a private room', async ({ open, press, choose, server, t }) => {
  const page = await open('/decks')
  const workshop = page.locator('.myDeck')
  await press(button(workshop, 'Decks'))
  const library = page.locator('.ws-library')
  await press(button(library, 'Filters'))
  const filters = page.locator('.orgSheet')
  await filters.getByLabel('Format', { exact: true }).selectOption('startup')
  await press(button(filters, 'Done'))
  await library.getByRole('heading', { name: source, exact: true }).waitFor()
  assert.equal(await library.locator('.ws-load').count(), 7)
  await library.getByRole('searchbox').fill(source)
  await press(library.locator('.ws-load').filter({ hasText: decks['startup-hb'].name }))
  await workshop.locator('.formatTrigger strong').filter({ hasText: 'Startup' }).waitFor()

  async function guide(root, deck) {
    await press(root.locator('.deck-inspect'))
    const dialog = page.getByRole('dialog', { name: deck.name, exact: true })
    await dialog.locator('.deck-guide').waitFor()
    assert.equal(await dialog.locator('.deck-guide p').count(), 2)
    assert.equal(await dialog.locator('.list button').count(), Object.keys(deck.cards).length + 1)
    await press(dialog.locator('.card-mention').first())
    await press(page.locator('dialog.wide > div > .exit'))
    await press(button(dialog, 'Close'))
  }
  await guide(workshop, decks['startup-hb'])
  await press(button(page.locator('.workshop-save'), 'Test'))
  const modes = page.locator('.deck-modes')
  const startup = button(modes, source)
  const seat = side => page.locator('.deckSeat.' + side)
  const selected = deck => seat(deck.side).locator('.changeDeck').filter({ hasText: deck.name }).waitFor()
  await selected(decks['startup-hb'])
  await reachable(startup)
  assert.equal(await startup.getAttribute('aria-pressed'), 'true')
  for (const deck of Object.values(decks)) {
    const faction = factions[cards[deck.identity].faction]
    await press(button(seat(deck.side).locator('.factions'), faction))
    await selected(deck)
  }
  await choose(button(modes, 'Faction sparring'))
  async function pin(own) {
    await press(page.locator('.formatTrigger'))
    await press(page.locator('.formatOther'))
    if (own) await page.locator('.formatField[data-field=family] select').selectOption('own')
    await press(page.locator('.formatActions .primary'))
  }
  await pin(false)
  await selected(sparringSets.faction['spar-shaper'])
  await selected(sparringSets.faction['spar-weyland'])
  await press(startup)
  await pin(true)
  await reachable(startup)
  assert.equal(await startup.getAttribute('aria-pressed'), 'true')
  const changeFormat = async family => {
    await press(page.locator('.formatTrigger'))
    await press(page.locator('.formatMenu [data-family=' + family + ']'))
  }
  await changeFormat('standard')
  await selected(sparringSets.faction['spar-shaper'])
  await changeFormat('startup')
  await selected(decks['startup-shaper'])
  await selected(decks['startup-weyland'])
  await press(page.locator('.practice header button[aria-pressed=false]'))

  async function pick(tab, deck) {
    const browser = tab.locator('.deckBrowse')
    await press(button(browser, 'Filters'))
    const panel = tab.locator('.orgSheet')
    await panel.getByLabel('Source', { exact: true }).selectOption('startup')
    await press(button(panel, 'Done'))
    const options = browser.locator('.useDeck')
    assert.equal(await options.count(), deck.side === 'corp' ? 4 : 3)
    await press(button(browser, 'Use ' + deck.name))
  }
  for (const deck of [decks['startup-criminal'], decks['startup-jinteki']]) {
    const root = seat(deck.side)
    await press(root.locator('.changeDeck'))
    await pick(page, deck)
    await selected(deck)
    await press(root.locator('.seatDetails'))
    await root.locator('.deckPlan').waitFor()
    if (deck.side === 'corp') {
      await press(root.locator('.deckPlan summary'))
      await root.locator('.deckPlan details[open]').waitFor()
    }
    await guide(root, deck)
  }
  await choose(page.locator('.practice-start button.primary'))
  const opening = page.locator('.boardCue')
  await opening.waitFor()
  assert.equal((await opening.innerText()).replace(/\s+/g, ' '), decks['startup-criminal'].opening)

  const player = await server.peer('Builder')
  t.after(() => player.ws.close())
  const room = await player.send('room', { format: 'startup', side: 'corp', private: true })
  const lobby = await open('/multiplayer/' + room, player)
  await press(lobby.locator('.mpChoose'))
  await pick(lobby, decks['startup-nbn'])
  await lobby.locator('.deckSeat.corp h3').filter({ hasText: decks['startup-nbn'].name }).waitFor()
})
