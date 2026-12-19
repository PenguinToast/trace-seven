// Run from game/ with libwebp. The published Midnight Sun Booster JPEGs
// have different trims and sometimes different typesetting from the HD
// scans. Use one registered source for both sizes and the paper plate.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'

const load = file => JSON.parse(readFileSync(file, 'utf8'))
const reprints = load('data/reprintSources.json')
const index = load('data/historicalHD.json')
const output = new URL('../public/historical-hd/', import.meta.url)
const digest = data => createHash('sha256').update(data).digest('hex')
function verified(path) {
  const hash = digest(readFileSync('../library' + path))
  if (!path.includes('/' + hash + '.')) throw Error('Incorrect scan: ' + path)
  return hash
}
mkdirSync(output, { recursive: true })
for (const [code, { art, large }] of Object.entries(reprints)) {
  if (!code.startsWith('32')) continue
  if (!/^32\d{3}$/.test(code) || !large) throw Error('Unknown booster: ' + code)
  const source = verified(art), hd = verified(large)
  const ppm = execFileSync('dwebp', ['../library' + large, '-quiet', '-resize', '300', '419', '-ppm', '-o', '-'])
  const thumb = execFileSync('cwebp', ['-quiet', '-q', '94', '-o', '-', '--', '-'], { input: ppm })
  writeFileSync(new URL(code + '-small.webp', output), thumb)
  index[code] = { source, hd, small: digest(thumb) }
}
const lines = Object.keys(index).sort().map(key => '  ' + JSON.stringify(key) + ': ' + JSON.stringify(index[key]))
writeFileSync(new URL('./historicalHD.json', import.meta.url), '{\n' + lines.join(',\n') + '\n}\n')
