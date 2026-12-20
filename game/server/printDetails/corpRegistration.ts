import { scanFits, printTrim } from './scanFit.ts'
// The FFG frame coordinates are measured on the standard Up and Over crop.
// Older source scans can be slightly squeezed in either direction. Register
// the line art, badge and influence track together against those printed frames.
type Registration = [x: number, y: number, sx: number, sy: number]
const original: Registration = [3.2, 4.5, .9867, .9869]
const alternate: Registration = [2.7, 4.3, .9903, .9884]
const alternateCrop = new Set([
  '03005', '03007', '03008', '03009', '03011', '03016', '03017', '03019', '03020',
  '03024', '03026', '04010', '04011', '04012', '04013', '04014', '04015', '04016',
  '04017', '04018', '04019', '04020', '04055', '04070', '04071', '04072', '04076',
  '04077', '04078', '04079', '04080', '04090', '04091', '04093', '04095', '04096',
  '04098', '04100', '06001',
])
const scans: Record<string, Registration> = {
  '01103': [2.5, 4.2, .9874, .9871],
  '23011': [2.2, 4.4, .9893, .986],
  '23045': [2.5, 4.2, .9881, .9879],
}

export function corpRegistration(code: string) {
  if (scanFits.has(code)) return printTrim
  const [x, y, sx, sy] = scans[code] ??
    (alternateCrop.has(code) ? alternate :
      code >= '06041' && code < '06061' ? [2.9, 4.8, .9879, .9881] :
      code >= '06021' && code < '06041' ? [2.6, 3.8, .9881, .988] :
      code < '06061' || code === '09001/1' || code.startsWith('23') ? original : [0, 0, 1, 1])
  return { x, y, sx, sy }
}
