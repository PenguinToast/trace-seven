import assert from 'node:assert/strict'
import test from 'node:test'
import { parseLobbyLink } from '../../ui/lobby/invite.ts'
import { readRoute, routeUrl, sharedReplayPath } from '../../ui/routeUrl.ts'

const origin = 'https://traceseven.example'
const open = (path: string) => readRoute(new URL(path, origin))

test('shared replay links keep keys out of HTTP requests and never take a perspective from the URL', () => {
  const path = sharedReplayPath('deal-A', 'private_key', 23)
  assert.equal(path, '/replay/deal-A?move=23#key=private_key')
  const link = open('/replay/deal-A?move=23&view=omni#key=private_key&watch=other&full=secret')
  assert.deepEqual(link, { page: 'shared', match: 'deal-A', key: 'private_key', move: 23 })
  assert.equal(routeUrl(link), path)
  for (const move of ['-1', '2.5', '4e2', '10x', '11111111111111111111']) {
    assert.deepEqual(open('/replay/deal-A?key=pretend&move=' + move),
      { page: 'shared', match: 'deal-A', key: '', move: 0 })
  }
})

test('seat bookmarks recover a replay position without carrying history filters or granting a view on a live board', () => {
  const bookmark = '/match/deal-A/replay?move=21&view=runner'
  const archive = { query: 'Jinteki', page: 2, status: 1, top: 180 }
  const visit = readRoute(new URL(bookmark, origin), { archive, fromHistory: true })
  assert.equal(routeUrl(visit), bookmark)
  const next = open(bookmark)
  assert(next.page === 'table')
  assert.equal(next.archive, undefined)
  assert.deepEqual(next.replay, { move: 21, perspective: 'runner' })
  assert.equal(routeUrl(open('/match/deal-A?move=9&view=omni')), '/match/deal-A')
  assert.equal(routeUrl(open('/match/deal-A/replay?move=5&view=other')), '/match/deal-A/replay?move=5')
})

test('public rooms, private invites and watch links still work when pasted or bookmarked', () => {
  for (const path of ['/?invite=room-B', '/#invite=room-B', '/multiplayer#room=room-B']) {
    assert.equal(routeUrl(open(path)), '/multiplayer#room=room-B')
  }
  for (const path of ['/multiplayer/room-B', '/multiplayer/room-B/decks', '/decks#room=room-B', '/multiplayer#room=room-B']) {
    assert.equal(routeUrl(open(path)), path)
    assert.deepEqual(parseLobbyLink(path, origin), { room: 'room-B' })
    assert.throws(() => parseLobbyLink('https://another.example' + path, origin), /different server/)
  }
  const watch = '/#watch=deal-A&full=private_key&as=corp'
  assert.equal(routeUrl(open(watch)), watch)
  const privateWatch = '/#watch=deal-A&access=public_key'
  assert.equal(routeUrl(open(privateWatch + '&as=corp')), privateWatch)
  assert.deepEqual(parseLobbyLink(privateWatch, origin),
    { match: 'deal-A', fullKey: undefined, watchKey: 'public_key', perspective: 'public' })
  for (const as of ['omni', 'corp', 'runner']) {
    const lobbyWatch = '/#watch=deal-A&as=' + as
    assert.equal(routeUrl(open(lobbyWatch)), lobbyWatch)
    assert.deepEqual(parseLobbyLink(lobbyWatch, origin), { match: 'deal-A', fullKey: undefined, perspective: as })
  }
  assert.equal(routeUrl(open('/#watch=deal-A&as=unknown')), '/#watch=deal-A')
})
