// The instances iterated here are live sockets or server results. Recover
// the input identities, retaining the concrete fan-out on each replica.
const replicas = ['left', 'right']
const spectators = ['corp', 'runner', 'admin']
const seats = ['corp', 'runner']
const tabs = 'const tabs = await Promise.all([left.signed(username, account.cookie), right.signed(username, account.cookie)])'
const peerList = 'const peers = [corp, runner, admin]'
const seatList = 'seats = [observe(corp), observe(runner)]'
const loops = new Map([
  ...['left', 'right'].map((side, index) => {
    const count = 13 + index
    return [`clusterEvents:${37 + index}:5`, [`socket of ${side}`, 'socket',
      Array.from({ length: count }, (_, i) => `${side}.${i + 1}`),
      `const ${side} = Array.from({ length: ${count} }, () => ({}))`]]
  }),
  ['spectatorChat:270:5', ['snap of [board, full, seat] as Snapshot[]', 'snap', ['board', 'full', 'seat']]],
  ['accountAccess:34:3', ['[code] of await closed', 'socket', ['local', 'remote'],
    "const closed = Promise.all([once(local.ws, 'close'), once(remote.ws, 'close')])"]],
  ['adminAccess:108:5', ['seat of seats', 'seat', seats, seatList]],
  ['adminAccess:132:5', ['seat of seats', 'seat', seats, seatList]],
  ['adminAccess:155:3', ['[code] of await Promise.all(closed)', 'socket', spectators,
    peerList, "const closed = peers.map(p => once(p.ws, 'close'))"]],
  ['adminAccess:156:3', ['feed of feeds', 'feed', spectators, peerList, 'const feeds = peers.map(observe)']],
  ['auth:101:3', ['id of saved.data.seenTips', 'id', ['board-jumps', 'card-menu', 'program-install'],
    "seenTips: ['board-jumps', 'card-menu', 'program-install']"]],
  ['auth:341:3', ['[code] of await closed', 'socket', replicas,
    'const tabs = [await left.signed(username, original.cookie), await right.signed(username, original.cookie)]',
    "const closed = Promise.all(tabs.map(tab => once(tab.ws, 'close')))"]],
  ['auth:344:3', ['{ cookie } of results', 'login', ['a', 'b'],
    "const results = await Promise.all([a('login', { email, password }), b('login', { email, password })])"]],
  ['auth:387:3', ['tab of [...tabs, inactive]', 'tab', [...replicas, 'inactive'], tabs]],
  ['auth:394:3', ['visit of visits', 'visit', ['a', 'b'],
    "const visits = await Promise.all([a, b].map(call => call('account?refresh', undefined, account.cookie)))"]],
  ['auth:413:3', ['tab of tabs', 'tab', replicas, tabs]],
  ['playerCard:81:3', ['info of await Promise.all([seated, inspected])', 'info', ['seated', 'inspected']]],
  ['playerCard:129:3', ['change of await Promise.all(updates)', 'change', ['runner', 'visitor'],
    'const updates = [runner, visitor].map(p => nextPush(p.ws,']],
  ['playerCard:227:5', ['game of [history.games[0], ...[both, runner, identities![0]].map(r => r.gamesRecent![0].brief)]',
    'game', ['history', 'both', 'runner', 'identity']]],
])

export function accountCases(at, header, prefix) {
  if (at === 'tests/server/playerCard.test.ts:198:3' &&
      header === 'for (const [viewer, wins] of [[host, 3], [opponent, 1]] as const)')
    return [{ viewer: 'host', wins: 3 }, { viewer: 'opponent', wins: 1 }]
  const row = loops.get(at.replace(/^tests\/server\/(\w+)\.test\.ts:/, '$1:'))
  if (!row) return
  const [loop, key, inputs, ...sources] = row
  if (header !== 'for (const ' + loop + ')' || !sources.every(text => prefix.includes(text)))
    throw Error('Review account traversal at ' + at)
  return inputs.map(value => ({ [key]: value }))
}
