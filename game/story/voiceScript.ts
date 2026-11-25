import { statSync } from 'node:fs'
import { script } from './recordedLines.ts'

if (process.argv.includes('--check')) {
  let bytes = 0
  for (const key of script.keys()) {
    const file = statSync(new URL('../public/voice/' + key + '.mp3', import.meta.url))
    if (!file.isFile() || !file.size) throw Error('Missing audio for ' + key)
    bytes += file.size
  }
  console.log(script.size + ' campaign clips · ' + bytes + ' bytes')
} else {
  console.log(JSON.stringify(Object.fromEntries(script)))
}
