import assert from 'node:assert/strict'
import test from 'node:test'
import { DatabaseError } from 'pg'
import { errorDetails, messageKeys, stackKeys } from '../../server/errorDetails.ts'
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

test('database messages survive without copying row details, query properties or injected frames into the stack', () => {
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
    'exception.type': 'DatabaseError', 'exception.code': '23505', 'exception.message': message,
    'exception.stacktrace': frames.join('\n'), stack_incomplete: 1,
  })
})

test('unexpected error messages are kept verbatim without exporting arbitrary properties or thrown values', () => {
  for (const error of [
    new Invalid('private-metric-test-input'), new TypeError("Cannot read properties of null (reading 'revision')"),
    new DatabaseError('duplicate key value violates unique constraint "game_receipts_pkey"', 42, 'error'),
    new SyntaxError("Unexpected token: '}' after basic move, game_constraint_example1"),
    Object.assign(Error('failure at /srv/game/path.ts:15\n  detail “你好”'), { name: 'SecretType', code: 'SECRET', cause: Error('Secret') }),
  ]) {
    const details = errorDetails(error)
    assert.equal(details['exception.message'], error.message)
    assert.equal(details['exception.code'], undefined)
    assert.doesNotMatch(JSON.stringify(details), /secret/i)
  }
  assert.deepEqual(errorDetails('private'), { 'exception.type': 'Unknown', stack_incomplete: 1 })
  const hostile = Object.defineProperty(Error(), 'stack', { get() { throw Error('private') } })
  assert.deepEqual(errorDetails(hostile), { 'exception.type': 'Error', stack_incomplete: 1 })
})

test('credential values are removed while unrelated response text, locations and line breaks survive', () => {
  const examples = [
    ['postgres://player:pw@db/game?sslmode=require failed', 'postgres://[REDACTED]@db/game?sslmode=require failed'],
    ['https://test.invalid/cb?code=abc&view=ok#key=def', 'https://test.invalid/cb?code=[REDACTED]&view=ok#key=[REDACTED]'],
    ['https://test.invalid/#google-email=abc', 'https://test.invalid/#google-email=[REDACTED]'],
    ['cookie: sid=abc; guest=xyz\r\nresponse rejected', 'cookie: [REDACTED]\nresponse rejected'],
    ['cookie=sid=abc; guest=xyz', 'cookie=[REDACTED]'],
    ['password is trial-123 for db', 'password is [REDACTED] for db'],
    ['A password is required', 'A password is required'],
    ['Authorization: Basic YTpi', 'Authorization: [REDACTED]'],
    ['auth failed: Bearer abc.def.ghi at gateway', 'auth failed: Bearer [REDACTED] at gateway'],
    ['{"newPassword":"open \\"sesame\\"","ok":false}', '{"newPassword":"[REDACTED]","ok":false}'],
    ['{"Cookie":"sid=abc; guest=xyz","ok":true}', '{"Cookie":"[REDACTED]","ok":true}'],
    ['connection failed password=abc+def=ghi code 500', 'connection failed password=[REDACTED] code 500'],
    ["api_key='abcdef' with sessionId=unknown", "api_key='[REDACTED]' with sessionId=[REDACTED]"],
    ['key rejected\n-----BEGIN RSA PRIVATE KEY-----\nabc\n-----END RSA PRIVATE KEY-----\nretry', 'key rejected\n[REDACTED]\nretry'],
    ['Key (password)=(hidden) already exists', 'Key (password)=([REDACTED]) already exists'],
    ['__Host-netrunner=abc; next/3.signature', '__Host-netrunner=[REDACTED]; [REDACTED]'],
  ]
  for (const [input, expected] of examples) assert.equal(errorDetails(Error(input))['exception.message'], expected)
  const nested = (value: string) => 'Error reading ' + JSON.stringify(JSON.stringify({
    password: value, emailToken: value, client_secret: value, position: 765,
  })) + ' after disconnect'
  assert.equal(errorDetails(Error(nested('a "quoted" secret')))['exception.message'], nested('[REDACTED]'))
  for (const token of ['ghp_faketoken', 'xoxb-abc-123', 'eyJabc.def.ghi', 're_example_token',
    'fC7uVhncG84WSWb3WkCQl7Pp', '1086ac258dc45ee9839bc887e6fdb7bdda64770700f123ac12663b7ab235fb92'])
    assert.equal(errorDetails(Error('rejected ' + token))['exception.message'], 'rejected [REDACTED]')
})

test('unlabelled configured credentials are matched literally, including decoded database passwords', () => {
  const saved = process.env.DATABASE_URL
  const key = 'TRACE7_TEST_API_KEY'
  const previous = process.env[key]
  try {
    process.env.DATABASE_URL = 'postgres://fake:dummy%40db@127.0.0.1/test'
    process.env[key] = 'a+b[e]z.0!'
    assert.equal(errorDetails(Error('rejected a+b[e]z.0!, dummy@db and dummy%40db'))['exception.message'],
      'rejected [REDACTED], [REDACTED] and [REDACTED]')
  } finally {
    if (previous === undefined) delete process.env[key]
    else process.env[key] = previous
    if (saved === undefined) delete process.env.DATABASE_URL
    else process.env.DATABASE_URL = saved
  }
})

test('message redaction happens before byte-bounded splitting and never cuts a Unicode character', () => {
  const prefix = 'x'.repeat(2047)
  const message = prefix + '🚀\n' + 'x'.repeat(2042) + ' password="tiny secret" ' + '雪'.repeat(1100)
  const details = errorDetails(Error(message))
  const parts = messageKeys.map(key => details[key])
  assert.ok(parts.every(value => typeof value === 'string' && Buffer.byteLength(value) <= 2048))
  assert.equal(parts[0], prefix)
  assert.equal(parts.join(''), message.replace('tiny secret', '[REDACTED]'))
  assert.equal(details.message_incomplete, undefined)
  const overflow = errorDetails(Error('雪'.repeat(50000)))
  assert.equal(overflow.message_incomplete, 1)
  assert.equal(messageKeys.map(key => overflow[key]).join(''), '雪'.repeat(4 * Math.floor(2048 / 3)))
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
