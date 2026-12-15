import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { ReplayReadError } from '../../engine/messageError.ts'
import { msg } from '../../engine/messages.ts'
import {
  compactReplayVersion, maxReplayBytes, playbackVersion, replayFormatVersion,
  type CompactTape, type PlaybackTape, type ReplayResponse, type Tape,
} from '../../protocol.ts'

export type ReplayFile = { tape: Tape; gzip?: () => Promise<Blob>; bookmark?: number }
export const replayOptions = {
  formatVersion: playbackVersion,
  compression: typeof DecompressionStream === 'function' ? 'gzip' : undefined,
}

export function checkReplayVersion(version: unknown) {
  // Unversioned exports already used the v1 snapshot layout.
  if (version !== undefined && version !== replayFormatVersion && version !== compactReplayVersion && version !== playbackVersion)
    throw new ReplayReadError(msg('This replay format version is unsupported. Try a newer version of Trace Seven.'))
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
  if ('replay' in response) return { ...await openReplay(response.replay), bookmark: response.bookmark }
  let gzip: Blob | undefined
  let tape: Tape | CompactTape | PlaybackTape
  if ('encoding' in response) {
    if (response.data.length > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
    const binary = atob(response.data)
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i)
    gzip = new Blob([bytes], { type: 'application/gzip' })
    tape = JSON.parse(await expandReplay(gzip))
  } else tape = response
  checkReplayVersion(tape.formatVersion)
  if (tape.formatVersion === playbackVersion) {
    const restored = restorePlayback(tape)
    // The compressed response may contain fields from a newer server.
    // Re-encode the known fields only when someone downloads the file.
    return { tape: restored, gzip: gzip && typeof CompressionStream === 'function'
      ? () => new Response(replayJSON(restored).stream().pipeThrough(new CompressionStream('gzip'))).blob()
      : undefined }
  }
  // An older server may answer during a rollout. Use the same historical
  // reader as a disk import, keeping the server's report cursor.
  const { readLegacy } = await import('./importReplay.ts')
  const { reportedMove } = tape
  const restored = readLegacy(tape)
  if (reportedMove !== undefined) restored.reportedMove = reportedMove
  return { tape: restored }
}

export function replayJSON(tape: Tape) {
  return new Blob([JSON.stringify(playbackTape(tape))], { type: 'application/json' })
}

export async function downloadReplay(tape: Tape, gzip?: ReplayFile['gzip']) {
  const link = document.createElement('a')
  const { corp, runner } = tape.views[0]
  const matchup = [corp.identity.id ?? 'corp', runner.identity.id ?? 'runner'].join('-vs-')
  link.download = 'trace-seven-' + matchup + '-' + tape.perspective + (gzip ? '.json.gz' : '.json')
  link.href = URL.createObjectURL(gzip ? await gzip() : replayJSON(tape))
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}
