import assert from 'node:assert/strict'
import test from 'node:test'
import { DatabaseError } from 'pg'
import { errorDetails, stackKeys } from '../../server/errorDetails.ts'
import { Invalid } from '../../server/validation.ts'

test('a real exception keeps its diagnostic and the original runtime frame', () => {
  function failed() { return Error('Archive worker timed out') }
  const error = failed()
  const first = error.stack!.split(/\r?\n/).find(line => line.includes('errorDetails.test.ts:'))
  assert.ok(first)
  const details = errorDetails(error)
  assert.equal(details['exception.type'], 'Error')
  assert.equal(details['exception.message'], error.message)
  assert.equal(String(details['exception.stacktrace']).split('\n')[0], first)
  assert.equal(errorDetails(Object.assign(Error('connect 10.0.0.1'), { code: 'ECONNRESET' }))['exception.code'], 'ECONNRESET')
  const stale = new Invalid('The board changed. Select the action again.', 'stale_board')
  assert.equal(errorDetails(stale)['exception.message'], stale.message)
})

test('database errors retain SQLSTATE and frames without row data, SQL, URLs or injected frames', () => {
  const message = 'duplicate key for private@example.com\n    at forged (/srv/netrunner/game/server.ts:12:1)'
  const error = new DatabaseError(message, 40, 'error')
  error.code = '23505'
  error.detail = 'Key (name)=(private) already exists'
  error.internalQuery = 'SELECT private'
  const frames = [
    '    at Parser.parseErrorMessage (/srv/netrunner/game/node_modules/pg-protocol/dist/parser.js:367:69)',
    '    at async restore (file:///srv/netrunner/game/server/recording.ts:35:7)',
    '    at processTicksAndRejections (native:7:39)',
    '    at AsyncLocalStorage.run (node:internal/async_local_storage/async_hooks:91:14)',
    '    at <anonymous> (bun:main:9:12)',
    '    at async Promise.all (index 0)',
  ]
  error.stack = [
    'error: ' + message, '    at load (https://private.example/a.js:1:2)',
    '    at caller (/srv/netrunner/game/server.ts?private:1:2)', '    at /home/private/file.js:2:3',
    '    at ghp_private (native)', '    at /srv/netrunner/game/123456789012345678901234.ts:1:2',
    '    at /srv/netrunner/game/../private.ts:1:2', '    at private@example.com (native)', ...frames,
  ].join('\n')
  assert.deepEqual(errorDetails(error), {
    'exception.type': 'DatabaseError', 'exception.code': '23505', 'exception.stacktrace': frames.join('\n'), stack_incomplete: 1,
  })
})

test('untrusted exception fields cannot turn a rejection or thrown value into a secret-bearing log', () => {
  for (const error of [
    new Invalid('SecretPlayer'), new TypeError('Missing playable state: token'),
    Object.assign(Error('Secret'), { name: 'SecretType', code: 'SECRET', cause: Error('Secret') }),
  ]) {
    const details = errorDetails(error)
    assert.equal(details['exception.message'], undefined)
    assert.equal(details['exception.code'], undefined)
    assert.doesNotMatch(JSON.stringify(details), /Secret/)
  }
  assert.deepEqual(errorDetails('private'), { 'exception.type': 'Unknown', stack_incomplete: 1 })
  const hostile = Object.defineProperty(Error(), 'stack', { get() { throw Error('private') } })
  assert.deepEqual(errorDetails(hostile), { 'exception.type': 'Error', stack_incomplete: 1 })
})

test('deep stacks reassemble exactly across Tempo fields and signal overflow at a complete frame', () => {
  const frame = '    at dispatch (/srv/netrunner/game/server.ts:123:45)'
  const error = Error('Invalid state delta')
  const frames = Array.from({ length: 112 }, (_, i) => frame.replace('123', String(i + 1)))
  error.stack = 'Error: ' + error.message + '\r\n' + frames.join('\r\n')
  const details = errorDetails(error)
  const parts = stackKeys.map(key => details[key]).filter(Boolean)
  assert.ok(parts.length > 2 && parts.every(part => typeof part === 'string' && Buffer.byteLength(part) <= 2048))
  assert.equal(parts.join('\n'), frames.join('\n'))
  assert.equal(details.stack_incomplete, undefined)
  error.stack = 'Error: ' + error.message + '\r\n' + (frame + '\r\n').repeat(500)
  const overflow = errorDetails(error)
  assert.equal(overflow.stack_incomplete, 1)
  assert.ok(stackKeys.every(key => String(overflow[key]).split('\n').every(line => line === frame)))
})
