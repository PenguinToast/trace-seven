import { randomBytes, createHash, scrypt, timingSafeEqual } from 'node:crypto'
import { minPasswordLength, maxPasswordLength } from '../../protocol.ts'
import { AccountError } from './input.ts'

export const secret = () => randomBytes(32).toString('base64url')
export const digest = (s: string) => createHash('sha256').update(s).digest('hex')
export const storageId = (owner: string) => digest('storage\0' + owner)

// Memory-bound asynchronous hashing. Cap the number of concurrent KDFs so
// logins cannot starve gameplay or the file-serving thread pool.
let hashing = 0
async function derive(pass: string, salt = secret(), version = 's2') {
  if (hashing >= 2) throw new AccountError(429, 'Too many sign-in attempts. Try again shortly.')
  hashing++
  try {
    const key = await new Promise<Buffer>((resolve, reject) => {
      scrypt(pass, salt, 64, { N: 131072, r: 8, p: 1, maxmem: 160 * 1024 * 1024 }, (err, key) =>
        err ? reject(err) : resolve(key),
      )
    })
    return version + '.' + salt + '.' + key.toString('hex')
  } finally {
    hashing--
  }
}
function newPassword(value: unknown, name: string) {
  const lengthMessage = `Use a password of ${minPasswordLength}–${maxPasswordLength} characters.`
  if (typeof value !== 'string' || value.length > 1024 || /[\uD800-\uDFFF]/u.test(value))
    throw new AccountError(400, lengthMessage)
  const pass = value.normalize('NFC')
  const length = [...pass].length
  if (length < minPasswordLength || length > maxPasswordLength) throw new AccountError(400, lengthMessage)
  // Reject predictable whole passwords, without imposing composition rules.
  const lower = pass.trim().toLowerCase()
  const common = [name.toLowerCase(), 'password', 'netrunner', 'trace7', 'letmein', 'qwertyuiop', 'correct horse battery staple']
  if (
    !lower ||
    /^(\S{1,8})\1+$/u.test(lower) ||
    ['0123456789', '9876543210', 'abcdefghijklmnopqrstuvwxyz', 'qwertyuiopasdfghjklzxcvbnm']
      .some((pattern) => pattern.repeat(14).includes(lower)) ||
    common.some((word) => lower.startsWith(word) && /^[\p{N}\p{P}\s]*$/u.test(lower.slice(word.length)))
  )
    throw new AccountError(400, 'This password is easy to guess. Try a longer, unique passphrase.')
  return pass
}
function equal(a: string, b: string) {
  return a.length === b.length && timingSafeEqual(Buffer.from(a), Buffer.from(b))
}

export function hashNewPassword(value: unknown, name: string) {
  return derive(newPassword(value, name))
}

export async function verifyPassword(value: unknown, stored?: string | null) {
  if (typeof value !== 'string' || value.length > 1024) return false
  const [version, salt] = stored?.split('.') ?? ['s2']
  // Legacy passwords were hashed byte for byte. Never normalize them.
  const pass = version === 's1' ? value : value.normalize('NFC')
  if (!pass.length || (version !== 's1' && /[\uD800-\uDFFF]/u.test(pass))) return false
  // Derive even if the lookup found no password or no account.
  const hash = await derive(pass, salt, version)
  return !!stored && equal(hash, stored)
}

export function verifyRecoveryCode(value: unknown, stored: string) {
  return typeof value === 'string' && equal(digest(value.trim()), stored)
}
