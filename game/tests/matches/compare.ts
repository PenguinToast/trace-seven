import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import type { EngineImage } from '../../engine/restore/engineState.ts'
import { cardAction, eventRef } from '../../engine/restore/positionSchema.ts'

// A completed run can still be in a pending second-run decision. A live
// match may share the granting play's immutable action and caption indices
// with that run. The persisted run and granting card store them by value.
function attribution(image: EngineImage) {
  const anchors = new Map<number, { codec: typeof cardAction | typeof eventRef; value: unknown }>()
  const codec = (field: string) => field === 'action' ? cardAction :
    field === 'playEntry' || field === 'play' ? eventRef : undefined

  const saved = JSON.stringify(image.resolution, (field, row) => {
    if (!row || !Object.hasOwn(row, '$id')) return row
    const schema = codec(field)
    if (!schema) return row
    // read rejects extra fields, missing fields, and nested rule references.
    const { $id, ...value } = row
    schema.read(value)
    assert.ok(Number.isSafeInteger($id) && !anchors.has($id))
    anchors.set($id, { codec: schema, value })
    return row
  })
  if (!anchors.size) return image
  const resolution = JSON.parse(saved, (field, row) => {
    if (!row || typeof row !== 'object') return row
    const anchor = anchors.get(row.$ref ?? row.$id)
    if (!anchor) return row
    assert.equal(codec(field), anchor.codec)
    if (Object.hasOwn(row, '$ref')) assert.deepEqual(Object.keys(row), ['$ref'])
    return anchor.value
  })
  return { ...image, resolution }
}

export function comparePrivate(actual: EngineImage, expected: EngineImage) {
  if (isDeepStrictEqual(actual, expected)) return
  const left = JSON.parse(JSON.stringify(actual)) as EngineImage
  const right = JSON.parse(JSON.stringify(expected)) as EngineImage
  if (!isDeepStrictEqual(left, right)) assert.deepEqual(attribution(left), attribution(right))
}
