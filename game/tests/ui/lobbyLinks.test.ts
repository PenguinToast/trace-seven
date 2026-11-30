import assert from 'node:assert/strict'
import test from 'node:test'
import { parseLobbyLink } from '../../ui/lobby/invite.ts'

const primary = 'https://traceseven.example'
const alias = 'https://netrunner.example'
const origins = [primary, alias]

test('room and spectator links from either configured host open on the current game connection', () => {
  for (const [current, other] of [[primary, alias], [alias, primary]]) {
    assert.deepEqual(parseLobbyLink(other + '/#invite=table-A', current, origins), { room: 'table-A' })
    assert.deepEqual(parseLobbyLink(other + '/?invite=old_invite', current, origins), { room: 'old_invite' })
    assert.deepEqual(parseLobbyLink(other + '/#watch=game-B', current, origins),
      { match: 'game-B', fullKey: undefined, perspective: 'public' })
    assert.deepEqual(parseLobbyLink(other + '/#watch=game-B&full=seat_key&as=runner', current, origins),
      { match: 'game-B', fullKey: 'seat_key', perspective: 'runner' })
  }
})

test('self-hosted and older lobbies accept local links and plain codes without trusting other servers', () => {
  const local = 'http://localhost:8080'
  assert.deepEqual(parseLobbyLink(' table-A ', local), { room: 'table-A' })
  assert.deepEqual(parseLobbyLink('/#invite=table-A', local), { room: 'table-A' })
  assert.deepEqual(parseLobbyLink(local + '/#watch=game-B', local),
    { match: 'game-B', fullKey: undefined, perspective: 'public' })
  for (const fragment of ['#invite=table-A', '#watch=game-B&full=seat_key']) {
    assert.throws(() => parseLobbyLink(primary + '/' + fragment, local), /different server/)
    for (const other of ['https://another.example', 'https://netrunner.example.invalid', 'http://netrunner.example',
      'https://netrunner.example:444', 'blob:' + alias, 'https://guest@netrunner.example'])
      assert.throws(() => parseLobbyLink(other + '/' + fragment, primary, origins), /different server/)
  }
})
