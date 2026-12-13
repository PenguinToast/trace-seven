import { randomBytes } from 'node:crypto'
import type { Client } from 'pg'
import { playerSections, type PlayerPrivacy } from '../playerCard.ts'
import { check, isRecord, type Fields } from './validation.ts'

export function validPrivacy(p: unknown): p is PlayerPrivacy {
  return isRecord(p) && (p.audience === 'private' || p.audience === 'link' || p.audience === 'public') &&
    Object.keys(p).length === playerSections.length + 1 && playerSections.every(k => typeof p[k] === 'boolean')
}

// A new audience always gets a new capability, even when moving from
// public to link-only. Concurrent first saves and stale tabs fail closed.
export async function setPlayerPrivacy(db: Client, owner: string, p: Fields) {
  const { privacy, revision, rotate } = p
  check(validPrivacy(privacy) && typeof revision === 'number' && Number.isSafeInteger(revision) &&
    revision >= 0 && revision < 2147483647 && (rotate === undefined || typeof rotate === 'boolean'))
  const key = privacy.audience === 'private' ? null : randomBytes(24).toString('base64url')
  const result = revision === 0
    ? await db.query('INSERT INTO player_cards(owner, privacy, revision, link_key) VALUES($1,$2,1,$3) ON CONFLICT (owner) DO NOTHING',
      [owner, privacy, key])
    : await db.query(`UPDATE player_cards SET privacy=$2, revision=revision+1,
        link_key=CASE WHEN $4 OR privacy->>'audience' <> $5 THEN $3 ELSE link_key END
      WHERE owner=$1 AND revision=$6`, [owner, privacy, key, !!rotate, privacy.audience, revision])
  check(result.rowCount, 'Privacy settings changed. Reopen your profile and try again.')
  // Receipts cannot disclose a link that was later revoked.
  return revision + 1
}
