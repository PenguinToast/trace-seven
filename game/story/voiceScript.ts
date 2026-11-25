import { statSync } from 'node:fs'
import { chapterCount, getChapter, type Flags, type Line } from './index.ts'
import { voiceKey } from './voiceKey.ts'

// Walk both aftermaths and every reachable set of prior choices.
const script = new Map<string, Line>()
function collect(n: number, flags: Flags) {
  for (const reason of [undefined, 'Flatline']) {
    const c = getChapter(n, flags, reason)
    const responses = c.choice?.options.map((o) => o.response) ?? []
    const cues = [...c.opening, c.winLine, c.lossLine, ...c.closing, ...responses]
    for (const { text, speaker, wire, recording } of cues) {
      const line = { text, speaker, wire, recording }
      const key = voiceKey(line)
      const old = script.get(key)
      if (old && JSON.stringify(old) !== JSON.stringify(line)) throw Error('Voice key collision ' + key)
      script.set(key, line)
    }
  }
  if (n === chapterCount) return
  const { choice } = getChapter(n, flags)
  if (!choice) collect(n + 1, flags)
  else for (const { value } of choice.options) collect(n + 1, { ...flags, [choice.key]: value })
}

collect(1, {})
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
