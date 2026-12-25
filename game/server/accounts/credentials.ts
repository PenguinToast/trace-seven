import { randomBytes, createHash } from 'node:crypto'

export const secret = () => randomBytes(32).toString('base64url')
export const digest = (s: string) => createHash('sha256').update(s).digest('hex')
