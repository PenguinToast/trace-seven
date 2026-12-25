import { randomBytes } from 'node:crypto'
import { before } from 'node:test'
import { library } from '../../lists.ts'
import { openings, prepareOpenings } from '../../rust/seeded.mjs'
import { peerSeat, session } from '../server/testServer.ts'

// Compile the test-only fixture before opening sockets or timing layouts.
before(prepareOpenings)

// The test binary creates the room and the signed opening in one transaction.
// The running server handles every subsequent action from the two real seats.
export async function seededRoom(server, t, title, decks, options) {
  const corp = await server.peer('Lex'), runner = await server.peer('Kai')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const seats = {
    corp: { ...peerSeat(corp.token), deck: decks.corp },
    runner: { ...peerSeat(runner.token), deck: decks.runner },
  }
  const room = randomBytes(18).toString('base64url')
  const [id] = await openings(server.database, [{ seats, title, options: { ...options, room, private: true } }])
  return { id, corp, runner, room, seats, ...session(id) }
}

// Keep two real seats connected so each can check their private projection
// and interrupt a choice. Add any scenario cards missing from the decks.
export async function choiceMatch(server, t, seed, setup, runnerDeck = library['starter-runner'], corpDeck = library.built, format = 'open', beforeHands) {
  function prepared(deck, preset) {
    const cards = { ...deck.cards }
    for (const id of new Set(preset))
      cards[id] = Math.max(cards[id] || 0, preset.filter(c => c === id).length)
    return { ...deck, format, cards }
  }
  const installed = setup.servers.flatMap(s => [...(s.ice ?? []), ...(s.root ?? [])])
  const { id, corp, runner, watch, move } = await seededRoom(server, t, 'Timing choices', {
    corp: prepared(corpDeck, [...installed, ...(setup.corp?.hand ?? []), ...(setup.corp?.discard ?? [])]),
    runner: prepared(runnerDeck, [...setup.rig, ...(setup.runner.hand ?? []), ...(setup.runner.discard ?? [])]),
  }, { seed, format, setup })
  if (beforeHands) await beforeHands({ id, corp, runner, move, watch })
  await move(corp, 'keep')
  await move(runner, 'keep')
  return { id, corp, runner, move, view: async peer => (await watch(peer)).view }
}

export const button = (page, name) => page.getByRole('button', { name, exact: true })
export const step = (page, state) => page.locator('.task[data-early-choice="' + state + '"]')
export const notice = (page, state) => step(page, state).locator('.movementNotice')
export const card = (page, name) => page.locator('.face[aria-label*="' + name + '"]').first()
export const action = (page, kind) => page.locator(':is(.task, .progressDock) [data-kind="' + kind + '"]')
