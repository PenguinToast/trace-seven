import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { ReplayReadError } from '../../engine/messageError.ts'
import { object } from '../../engine/replayBoard.ts'
import { msg } from '../../engine/messages.ts'
import {
  compactReplayVersion, maxReplayBytes, playbackVersion, replayFormatVersion,
  type ReplayDelivery, type ReplayMetadata, type ReplayResponse, type Tape,
} from '../../protocol.ts'

export type ReplayFile = ReplayMetadata & { tape: Tape; gzip?: () => Promise<Blob>; bookmark?: number }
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
  const payload = 'replay' in response ? response.replay : response
  const bookmark = 'replay' in response ? response.bookmark : undefined
  let reply: ReplayDelivery
  if ('encoding' in payload) {
    if (payload.data.length > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
    const binary = atob(payload.data)
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i)
    reply = JSON.parse(await expandReplay(new Blob([bytes], { type: 'application/gzip' })))
  } else reply = payload
  checkReplayVersion(reply.formatVersion)
  // Read these before the historical reader discards unknown fields. Only
  // an RPC response may supply navigation and finished-seat statistics.
  const { reportedMove } = reply
  const opponentClicks = reply.formatVersion === playbackVersion ? reply.opponentClicks : undefined
  const tape = reply.formatVersion === playbackVersion
    ? restorePlayback(reply) : (await import('./importReplay.ts')).readLegacy(reply)
  const file: ReplayFile = { tape }
  for (const index of [reportedMove, bookmark]) {
    if (index !== undefined && (!Number.isSafeInteger(index) || index < 0 || index >= tape.views.length))
      throw Error('This file is missing a valid replay header.')
  }
  if (reportedMove !== undefined) file.reportedMove = reportedMove
  if (bookmark !== undefined) file.bookmark = bookmark
  if (opponentClicks !== undefined) {
    if (!tape.views.at(-1)?.winner || tape.perspective === 'omni' || !object(opponentClicks) ||
        ![opponentClicks.basicDraw, opponentClicks.basicCredit].every(n => Number.isSafeInteger(n) && n >= 0) ||
        opponentClicks.basicDraw + opponentClicks.basicCredit >= tape.views.length)
      throw Error('This file is missing a valid replay header.')
    file.opponentClicks = { basicDraw: opponentClicks.basicDraw, basicCredit: opponentClicks.basicCredit }
  }
  // Compress only the portable recording, never the original RPC bytes.
  if ('encoding' in payload && reply.formatVersion === playbackVersion && typeof CompressionStream === 'function')
    file.gzip = () => new Response(replayJSON(tape).stream().pipeThrough(new CompressionStream('gzip'))).blob()
  return file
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
