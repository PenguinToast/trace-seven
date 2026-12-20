import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { brotliCompressSync } from 'node:zlib'

const sha = bytes => createHash('sha256').update(bytes).digest('hex')

test('CI reuses only verified printings and produces the same metadata as an offline image', t => {
  const root = mkdtempSync(join(realpathSync(tmpdir()), 'trace7-archive-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const write = (name, bytes) => writeFileSync(join(root, name), bytes)
  const read = name => readFileSync(join(root, name))
  for (const dir of ['deploy', 'server', 'public', 'data/faceArchive/images', 'data/faceArchive/prints'])
    mkdirSync(join(root, dir), { recursive: true })
  for (const file of ['deploy/stage-media.mjs', 'server/archiveFaces.ts', 'server/mediaManifest.ts'])
    copyFileSync(new URL('../' + file, import.meta.url), join(root, file))
  write('package.json', '{"type":"module"}')
  write('key', Buffer.alloc(32, 1))
  write('public/clip.mp3', 'voice')

  const image = Buffer.from('shared scan')
  const imageFile = 'data/faceArchive/images/' + sha(image) + '.webp'
  write(imageFile, image)
  const prints = {}
  const paths = new Set(['/clip.mp3'])
  function printing(code, title, declared = title) {
    const faces = {}
    for (const lang of ['en', 'fr']) {
      const path = '/historical/' + lang + '/' + code + '.svg'
      paths.add(path)
      const start = text => '<svg lang="' + lang + '"><title>' + text + '</title><image href="data:image/webp;base64,'
      const end = '"/></svg>'
      const digest = sha(start(declared) + image.toString('base64') + end)
      faces[path] = [digest, [start(title), sha(image), end]]
    }
    const record = brotliCompressSync(JSON.stringify(faces))
    write('data/faceArchive/prints/' + code + '.br', record)
    prints[code] = sha(record)
    write('data/faceArchive/index.json', JSON.stringify({ version: 1, prints, sources: { [sha(image)]: null } }))
  }
  printing('01001', 'One')
  printing('01002', 'Two')
  write('paths.json', JSON.stringify([...paths]))

  const run = (...args) => spawnSync(process.execPath,
    ['--experimental-strip-types', 'deploy/stage-media.mjs', 'paths.json', ...args], { cwd: root, encoding: 'utf8' })
  function offline() {
    const result = run('offline')
    assert.equal(result.status, 0, result.stderr)
  }
  function check(hits) {
    const result = run('ci', 'cache', 'key')
    assert.equal(result.status, 0, result.stderr)
    assert.ok(result.stdout.includes(`${hits} faces reused, ${4 - hits} reconstructed`), result.stdout)
    const files = ['index.json', 'media-manifest.json']
    assert.deepEqual(readdirSync(join(root, 'ci')).sort(), files)
    for (const file of files) assert.deepEqual(read('ci/' + file), read('offline/' + file))
  }
  function reject(message) {
    const result = run('ci', 'cache', 'key')
    assert.notEqual(result.status, 0)
    assert.match(result.stderr, message)
  }

  offline()
  assert.equal(readdirSync(join(root, 'offline/objects')).length, 5)
  check(0)
  check(4)
  write('cache', read('cache').toString().replace(/"size":\d+/, '"size":1'))
  check(0)
  write('key', Buffer.alloc(32, 2))
  check(0)

  write(imageFile, 'broken scan')
  reject(/Changed archived card media/)
  write(imageFile, image)
  write('data/faceArchive/prints/01001.br', 'broken record')
  reject(/Changed archived card media/)
  // A new, valid record cannot reuse the old SVG's declared digest.
  printing('01001', 'New', 'One')
  reject(/Incorrect archived card face/)
  printing('01001', 'New')
  offline()
  check(2)
  check(4)
})
