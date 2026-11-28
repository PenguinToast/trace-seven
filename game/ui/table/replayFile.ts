import { maxReplayBytes, type ReplayResponse, type Tape } from '../../protocol.ts'

export type ReplayFile = { tape: Tape; gzip?: Blob }

export async function openReplay(response: ReplayResponse): Promise<ReplayFile> {
  if (!('encoding' in response)) return { tape: response }
  if (response.data.length > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
  const binary = atob(response.data)
  const bytes = new Uint8Array(binary.length)
  for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i)
  const gzip = new Blob([bytes], { type: 'application/gzip' })
  let expanded = 0
  const json = gzip.stream().pipeThrough(new DecompressionStream('gzip')).pipeThrough(new TransformStream({
    transform(chunk: Uint8Array, out) {
      expanded += chunk.byteLength
      if (expanded > maxReplayBytes) throw Error('Replay exceeds 32 MiB.')
      out.enqueue(chunk)
    },
  }))
  // Keep these exact bytes with the decoded perspective for instant export.
  return { tape: await new Response(json).json(), gzip }
}

export function downloadReplay(tape: Tape, gzip?: Blob) {
  const link = document.createElement('a')
  link.download = 'trace-seven-' + tape.perspective + (gzip ? '.json.gz' : '.json')
  link.href = URL.createObjectURL(gzip ?? new Blob([JSON.stringify(tape)], { type: 'application/json' }))
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}
