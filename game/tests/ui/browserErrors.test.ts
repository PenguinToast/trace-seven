import assert from 'node:assert/strict'
import test from 'node:test'
import { MessageError } from '../../engine/messageError.ts'
import { msg } from '../../engine/messages.ts'
import { browserReporter, RequestError } from '../../ui/browserErrors.ts'

const main = 'https://game.test/static/' + 'b'.repeat(64) + '.js'
const lazy = 'https://game.test/modules/pages/' + 'c'.repeat(64) + '.js'
const scripts = () => new Map([[main, 'bbbbbbbbbbbb'], [lazy, 'cccccccccccc']])
const request = 'a'.repeat(64)
const match = 'A_2-b6'.repeat(4)
const page = (path: string) => () => new URL(path, 'https://game.test')
function fault(stack: string, error = new TypeError('private message')) {
  error.stack = stack
  return error
}

test('Reports include a game route and pinned script locations without access keys, cookies, referrer or error text', t => {
  const post = t.mock.method(globalThis, 'fetch', async () => new Response())
  const { report } = browserReporter(scripts, page('/match/' + match + '/replay?step=3&extra=secret#key=secret'))
  const stack = [
    'TypeError: private message',
    '    at privateName (' + main + ':1:278)',
    '    at ' + main + '?invite=secret:1:246',
    '    at https://other.test/static/' + 'b'.repeat(64) + '.js:1:36',
    '    at https://game.test/static/' + 'd'.repeat(64) + '.js:1:24',
    '    at ' + main + ':1:922',
    'privateName@' + lazy + '?retry=2:4:87',
    '@' + lazy + ':2:77',
    '    at ' + main + ':0:11',
    '    at ' + main + ':1:10000001',
    '    at ' + main + ':1:82',
    '    at ' + main + ':1:83',
  ].join('\n')
  report(fault(stack), 'react')
  report(fault(stack), 'error')
  assert.equal(post.mock.callCount(), 1)
  const [url, init] = post.mock.calls[0].arguments
  assert.equal(url, '/browser-error')
  assert.equal(init?.credentials, 'omit')
  assert.equal(init?.referrerPolicy, 'no-referrer')
  assert.equal(init?.mode, 'same-origin')
  assert.equal(init?.redirect, 'error')
  assert.deepEqual(JSON.parse(String(init?.body)), {
    kind: 'TypeError', source: 'react', route: 'replay', match, step: 3,
    frames: [
      { module: 'bbbbbbbbbbbb', line: 1, column: 278 },
      { module: 'bbbbbbbbbbbb', line: 1, column: 922 },
      { module: 'cccccccccccc', line: 4, column: 87 },
      { module: 'cccccccccccc', line: 2, column: 77 },
      { module: 'bbbbbbbbbbbb', line: 1, column: 82 },
    ],
  })
})

test('React commit failures keep the throw site and nearest pinned components, even if the window reports them again', t => {
  const post = t.mock.method(globalThis, 'fetch', async () => new Response())
  const { report, reportReact } = browserReporter(scripts, page('/match/' + match))
  const stack = [1, 2, 3, 4, 5].map(column => '    at ' + main + ':551:' + column).join('\n')
  const componentStack = [
    '    at button (<anonymous>)',
    '    at Private (https://extension.test/app.js:1:27)',
    '    at Secret (' + lazy + '?key=secret:1:38)',
    '    at Duplicate (' + main + ':551:1)',
    '    at Child (' + lazy + ':15:39)',
    '    at Wrapper (' + lazy + ':15:39)',
    'Parent@' + main + ':72:23',
    '    at Boundary (' + main + ':319:2394)',
  ].join('\n')
  reportReact(fault(stack), { componentStack })
  report(fault(stack), 'error')
  reportReact(fault('    at https://extension.test/app.js:1:27'), { componentStack })
  assert.equal(post.mock.callCount(), 1)
  assert.deepEqual(JSON.parse(String(post.mock.calls[0].arguments[1]?.body)), {
    kind: 'TypeError', source: 'react', route: 'match', match,
    frames: [
      { module: 'bbbbbbbbbbbb', line: 551, column: 1 },
      { module: 'bbbbbbbbbbbb', line: 551, column: 2 },
      { module: 'bbbbbbbbbbbb', line: 551, column: 3 },
      { module: 'cccccccccccc', line: 15, column: 39 },
      { module: 'bbbbbbbbbbbb', line: 72, column: 23 },
    ],
  })
  reportReact(fault(stack + '0'), { componentStack: null })
  assert.equal(JSON.parse(String(post.mock.calls[1].arguments[1]?.body)).frames.at(-1).column, 50)
})

test('The handshaken socket carries all errors but only a reply or decode failure has a request ID', t => {
  const send = t.mock.fn((_data: string) => {})
  const socket = { send, readyState: 1, bufferedAmount: 0 }
  const post = t.mock.method(globalThis, 'fetch', async () => new Response())
  const { report, connected } = browserReporter(scripts, page('/match/' + match + '?step=24#key=secret'))
  connected(socket, true)
  const problem = fault('@' + lazy + ':3:19')
  report(problem, 'decode', socket, request)
  report(problem, 'error')
  assert.equal(send.mock.callCount(), 1)
  assert.deepEqual(JSON.parse(send.mock.calls[0].arguments[0]), {
    browserError: { kind: 'TypeError', source: 'decode', route: 'match', match, request, frames: [{ module: 'cccccccccccc', line: 3, column: 19 }] },
  })
  assert.equal(post.mock.callCount(), 0)
  report(fault('@' + lazy + ':1:51'), 'error', socket, request)
  report(fault('@' + lazy + ':3:53'), 'rejection')
  report(fault('@' + lazy + ':2:52'), 'react')
  assert.equal(send.mock.callCount(), 4)
  assert.equal(post.mock.callCount(), 0)
  for (const { arguments: [raw] } of send.mock.calls.slice(1))
    assert.equal('request' in JSON.parse(raw).browserError, false)
})

test('Legacy servers, stale replies and teardown use uncredentialed HTTP without transferring a request to the new account', t => {
  const send = t.mock.fn((_data: string) => {})
  const old = { send, readyState: 1, bufferedAmount: 0 }, current = { ...old }
  const post = t.mock.method(globalThis, 'fetch', async () => new Response())
  const { report, connected, disconnected } = browserReporter(scripts, page('/replay/' + match + '?step=0#key=secret'))
  connected(old, false)
  report(fault('@' + lazy + ':1:51'), 'reply', old, request)
  connected(current, true)
  disconnected(old)
  report(fault('@' + lazy + ':3:53'), 'reply', old, request)
  report(fault('@' + lazy + ':2:52'), 'error')
  disconnected(current)
  report(fault('@' + lazy + ':6:18'), 'react')
  assert.equal(send.mock.callCount(), 1)
  assert.deepEqual(JSON.parse(send.mock.calls[0].arguments[0]), {
    browserError: { kind: 'TypeError', source: 'error', route: 'shared', match, step: 0, frames: [{ module: 'cccccccccccc', line: 2, column: 52 }] },
  })
  assert.equal(post.mock.callCount(), 3)
  for (const { arguments: [, init] } of post.mock.calls) {
    const fault = JSON.parse(String(init?.body))
    assert.equal(init?.credentials, 'omit')
    assert.equal('request' in fault, false)
    assert.equal(fault.match, match)
    assert.equal(fault.step, 0)
  }
})

test('Room IDs, legacy or relative replay steps and invalid game IDs are excluded', t => {
  const post = t.mock.method(globalThis, 'fetch', async () => new Response())
  for (const [path, route, id] of [
    ['/multiplayer/' + match, 'lobby'],
    ['/match/' + match + '/replay?invite=secret', 'lobby'],
    ['/match/private/replay?step=4', 'replay'],
    ['/match/' + match + '/replay?move=7', 'replay', match],
    ['/match/' + match + '/replay?step=last-1', 'replay', match],
    ['/replay/' + match + '?step=2147483648', 'shared', match],
    ['/#watch=' + match + '&access=secret', 'spectate', match],
    ['/admin#live=' + match + '&q=secret', 'admin_live', match],
    ['/admin#replay=' + match + '&report=secret', 'admin_replay', match],
  ]) {
    const { report } = browserReporter(scripts, page(path))
    report(fault('@' + main + ':1:88'), 'error')
    const data = JSON.parse(String(post.mock.calls.at(-1)?.arguments[1]?.body))
    assert.equal(data.route, route)
    assert.equal(data.match, id)
    assert.equal('step' in data, false)
    assert(!JSON.stringify(data).includes('secret'))
  }
})

test('Expected failures and invalid stacks consume no budget, and reporting cannot break recovery', t => {
  const post = t.mock.method(globalThis, 'fetch', () => { throw Error('blocked') })
  const { report } = browserReporter(scripts, page('/'))
  const line = '    at ' + main + ':2:'
  for (const error of [new MessageError(msg('Keep hand')), new RequestError('reconnecting')])
    report(fault(line + '4', error), 'rejection')
  report(fault('    at https://extension.test/script.js:1:1'), 'error')
  report(Object.defineProperty(Error(), 'stack', { get() { throw Error('unreadable') } }), 'rejection')
  report('not an exception', 'rejection')
  assert.equal(post.mock.callCount(), 0)
  for (let i = 1; i <= 6; i++)
    report(fault(line + i, Object.assign(Error(), { name: 'private class' })), 'rejection')
  assert.equal(post.mock.callCount(), 4)
  assert.equal(JSON.parse(String(post.mock.calls[0].arguments[1]?.body)).kind, 'Error')
})
