export function normalize(value: string) {
  return value.replace(/™/g, '').normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase()
    .replace(/['’ʼ]/g, '').replace(/r&d/g, 'rd').replace(/[^\p{L}\p{N}]+/gu, ' ').trim()
}
