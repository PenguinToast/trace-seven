import { createHash } from 'node:crypto'

export function clusterChannel(schema: string, topic: 'account' | 'game') {
  // LISTEN identifiers are limited to 63 bytes, and cannot be parameters.
  return 'netrunner_' + topic + '_' + createHash('sha256').update(schema).digest('hex').slice(0, 40)
}
