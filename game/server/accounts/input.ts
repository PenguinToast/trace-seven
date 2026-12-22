import type { Request } from '../channel.ts'
import { isRecord } from '../validation.ts'

export const maxSaveBytes = 1024 * 1024
export const saveTooLarge = 'Save is too large (maximum 1 MB).'

export class AccountError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export const tokenOK = (s: unknown): s is string => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s)

export function emailAddress(input: unknown) {
  if (typeof input !== 'string') throw new AccountError(400, 'Enter a valid email address.')
  const email = input.trim().toLowerCase()
  const parts = email.split('@')
  if (parts.length !== 2 || email.length > 254 || parts[0].length > 64 ||
      !/^[a-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[a-z0-9!#$%&'*+/=?^_`{|}~-]+)*$/.test(parts[0]) ||
      !/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/.test(parts[1]))
    throw new AccountError(400, 'Enter a valid email address.')
  return email
}

export function username(value: unknown) {
  if (typeof value !== 'string' || !/^[a-zA-Z0-9_]{3,24}$/.test(value))
    throw new AccountError(400, 'Use 3–24 letters, numbers or underscores for your display name.')
  return value
}

export async function readBody(req: Request, save: boolean) {
  if (!/^application\/json(?:;|$)/i.test(req.headers['content-type'] || ''))
    throw new AccountError(415, 'Expected JSON.')
  const chunks: Buffer[] = []
  const limit = save ? maxSaveBytes : 8192
  const oversized = () => new AccountError(413, save ? saveTooLarge : 'Request is too large.')
  if (Number(req.headers['content-length']) > limit) throw oversized()
  let size = 0
  for await (const part of 'body' in req ? [req.body] : req.iterator({ destroyOnReturn: false })) {
    size += part.length
    if (size > limit) throw oversized()
    chunks.push(part)
  }
  try {
    const data = JSON.parse(Buffer.concat(chunks).toString('utf8'))
    if (isRecord(data)) return data
  } catch {}
  throw new AccountError(400, 'Invalid JSON.')
}
