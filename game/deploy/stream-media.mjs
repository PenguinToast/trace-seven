import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { readMedia } from './stage-media.mjs'

// The packer supplies validated paths in archive order and verifies each
// exact-length slice. Stdout carries only bytes, even on a full seed.
for (const path of JSON.parse(readFileSync(0, 'utf8'))) {
  const { bytes } = readMedia(path)
  if (!process.stdout.write(bytes)) await once(process.stdout, 'drain')
}
