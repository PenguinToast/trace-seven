import { library } from '../../lists.ts'
import { matchStore } from '../../server/matchStore.ts'
import { peerSeat, session } from '../server/testServer.ts'

// Keep two real seats connected so each can check their private projection
// and interrupt a choice. Add any scenario cards missing from the decks.
export async function choiceMatch(server, t, seed, setup, runnerDeck = library['starter-runner'], corpDeck = library.built, format = 'open', beforeHands) {
  const corp = await server.peer('Lex'), runner = await server.peer('Kai')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  function seat(peer, deck, preset) {
    const cards = { ...deck.cards }
    for (const id of new Set(preset))
      cards[id] = Math.max(cards[id] || 0, preset.filter(c => c === id).length)
    return { ...peerSeat(peer.token), deck: { ...deck, format, cards } }
  }
  const store = matchStore(server.db)
  const room = await corp.send('room', { side: 'corp', format, private: true })
  await runner.send('join', { room, side: 'runner' })
  const installed = setup.servers.flatMap(s => [...(s.ice ?? []), ...(s.root ?? [])])
  const { id } = await store.create({
    corp: seat(corp, corpDeck, [...installed, ...(setup.corp?.hand ?? [])]),
    runner: seat(runner, runnerDeck, [...setup.rig, ...(setup.runner.hand ?? [])]),
  }, 'Timing choices', { room, seed, setup })
  await store.saveRoom({ ...await store.get('rooms', room), match: id })
  const { watch, move } = session(id)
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
