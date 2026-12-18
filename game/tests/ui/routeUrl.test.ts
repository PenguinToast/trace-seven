import assert from 'node:assert/strict'
import test from 'node:test'
import { parseLobbyLink } from '../../ui/lobby/invite.ts'
import { readRoute, routeUrl, sharedReplayPath } from '../../ui/routeUrl.ts'

const origin = 'https://traceseven.example'
const open = (path: string) => readRoute(new URL(path, origin))

test('a shared profile link never opens an owner panel or inherits private return context', () => {
  const state = { profileDepth: 1, profileBack: true }
  for (const path of ['/profile/personalize', '/profile/achievements', '/profile/achievements/heist']) {
    assert.equal(routeUrl(open(path)), path)
    const tab = readRoute(new URL(path, origin), state)
    assert(tab.page === 'profile' && tab.profileDepth === 1 && tab.profileBack === undefined)
    assert.equal(routeUrl(tab), path)
    for (const [key, playerKey] of [['visitor', 'visitor'], ['bad%2Fkey', '']]) {
      const route = readRoute(new URL(path + '#key=' + key, origin), state)
      assert.deepEqual(route, { page: 'profile', playerKey })
      assert.equal(routeUrl(route), '/profile#key=' + playerKey)
    }
  }
  const legacy = readRoute(new URL('/profile/achievements/heist', origin), { achievementDepth: 2 })
  assert(legacy.page === 'profile' && legacy.profileDepth === 2)
})

test('only puzzle play links carry a grant, and only in the fragment', () => {
  const path = '/puzzles/play/user-example'
  assert.equal(routeUrl(open(path + '?key=pretend')), path)
  assert.equal(routeUrl(open(path + '#key=bad%2Fkey')), path)
  assert.equal(routeUrl(open(path + '?view=omni#key=private_key&watch=elsewhere')), path + '#key=private_key')
  for (const address of ['/puzzles/edit/example', '/puzzles/mine', '/puzzles/community'])
    assert.equal(routeUrl(open(address + '#key=private_key')), address)
})

test('shared replay links keep keys out of HTTP requests and never take a perspective from the URL', () => {
  const path = sharedReplayPath('deal-A', 'private_key', 23)
  assert.equal(path, '/replay/deal-A?step=23#key=private_key')
  const link = open('/replay/deal-A?step=23&view=omni#key=private_key&watch=other&full=secret')
  assert.deepEqual(link, { page: 'shared', match: 'deal-A', key: 'private_key', move: 23 })
  assert.equal(routeUrl(link), path)
  for (const move of ['-1', '2.5', '4e2', '10x', '11111111111111111111']) {
    assert.deepEqual(open('/replay/deal-A?key=pretend&move=' + move),
      { page: 'shared', match: 'deal-A', key: '', move: 0 })
  }
})

test('seat bookmarks recover a replay position without carrying history filters or granting a view on a live board', () => {
  const bookmark = '/match/deal-A/replay?step=21&view=runner'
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

test('refreshing before the result replay loads keeps the requested final or previous move', () => {
  for (const fromEnd of [0, 1] as const) {
    const replay = { fromEnd, move: 0, perspective: 'corp' } as const
    const restored = open(routeUrl({ page: 'table', match: 'deal-A', fromBriefing: false, replay }))
    assert(restored.page === 'table')
    assert.deepEqual(restored.replay, replay)
    const move = 21 - fromEnd
    assert.equal(routeUrl({ ...restored, replay: { move, perspective: replay.perspective } }),
      '/match/deal-A/replay?step=' + move + '&view=corp')
  }
})

test('legacy bookmarks retain their original cursor until the server resolves it', () => {
  const paths = ['/replay/deal-A?move=4#key=private_key', '/match/deal-A/replay?move=4&view=runner',
    '/admin#replay=deal-A&report=issue&move=4']
  for (const path of paths) {
    const route = open(path)
    const cursor = route.page === 'shared' ? route : route.page === 'admin' ? route.adminTable
      : route.page === 'table' ? route.replay : undefined
    assert.equal(cursor?.move, 4)
    assert.equal(cursor?.legacy, true)
    assert.equal(routeUrl(route), path)
    const current = path.replace('move=4', 'step=3')
    assert.equal(routeUrl(open(current)), current)
  }
  assert.equal(routeUrl(open('/replay/deal-A?move=4&step=3#key=private_key')), '/replay/deal-A?step=3#key=private_key')
})

test('admin bookmarks keep the search and applicable filters in the fragment without sharing the page cutoff', () => {
  const path = '/admin#tab=live&kind=private&recent=1&sort=oldest&q=%40Alice&page=2&live=deal-A'
  const restored = readRoute(new URL(path, origin), { adminAsOf: 100 })
  assert(restored.page === 'admin')
  assert.equal(restored.admin?.asOf, 100)
  assert.equal(routeUrl(restored), path)
  assert.equal(routeUrl(open('/admin?kind=private#tab=users&kind=solo&sort=activity&recent=1&outcome=live')), '/admin#tab=users')
  assert.equal(routeUrl(open('/admin#tab=replays&outcome=finished&sort=activity&closed=1')), '/admin#tab=replays&outcome=finished&sort=activity')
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
