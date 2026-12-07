import { promoteDecisions, promoteView } from '../../engine/promoteReplay.ts'
import { compactTape, restoreTape } from '../../engine/recordedMessages.ts'
import { compactReplayVersion, maxReplayBytes, replayFormatVersion, type CompactTape, type ReplayResponse, type Tape } from '../../protocol.ts'

export type ReplayFile = { tape: Tape; gzip?: Blob }
export const replayOptions = {
  formatVersion: compactReplayVersion,
  compression: typeof DecompressionStream === 'function' ? 'gzip' : undefined,
}

export function checkReplayVersion(version: unknown) {
  // Unversioned exports already used the v1 snapshot layout.
  if (version !== undefined && version !== replayFormatVersion && version !== compactReplayVersion)
    throw Error('This replay format version is unsupported. Try a newer version of Trace Seven.')
}

export async function expandReplay(gzip: Blob): Promise<string> {
  if (typeof DecompressionStream !== 'function')
    throw Error('This browser cannot open gzip files. Uncompress the replay and open the JSON file.')
  let expanded = 0
  const json = gzip.stream().pipeThrough(new DecompressionStream('gzip')).pipeThrough(new TransformStream({
    transform(chunk: Uint8Array, out) {
      expanded += chunk.byteLength
      if (expanded > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
      out.enqueue(chunk)
    },
  }))
  try {
    return await new Response(json).text()
  } catch {
    if (expanded > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
    throw Error('The compressed replay is damaged or incomplete.')
  }
}

export async function openReplay(response: ReplayResponse): Promise<ReplayFile> {
  let gzip: Blob | undefined
  let tape: Tape | CompactTape
  if ('encoding' in response) {
    if (response.data.length > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
    const binary = atob(response.data)
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i)
    gzip = new Blob([bytes], { type: 'application/gzip' })
    tape = JSON.parse(await expandReplay(gzip))
  } else tape = response
  checkReplayVersion(tape.formatVersion)
  // Only compact server responses are safe to reuse as downloads. A v1
  // server may include both representations, even for a brand new game.
  if (tape.formatVersion === compactReplayVersion) return { tape: restoreTape(tape), gzip }
  promoteDecisions(tape)
  for (const view of tape.views) promoteView(view)
  return { tape: { ...tape, formatVersion: replayFormatVersion } }
}

export function replayJSON(tape: Tape) {
  return new Blob([JSON.stringify(compactTape(tape))], { type: 'application/json' })
}

export function downloadReplay(tape: Tape, gzip?: Blob) {
  const link = document.createElement('a')
  const { corp, runner } = tape.views[0]
  const matchup = [corp.identity.id ?? 'corp', runner.identity.id ?? 'runner'].join('-vs-')
  link.download = 'trace-seven-' + matchup + '-' + tape.perspective + (gzip ? '.json.gz' : '.json')
  link.href = URL.createObjectURL(gzip ?? replayJSON(tape))
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}
