// Mixed install menus have two different destinations. Only the wire
// key (also used by the install cost and choice identity) encodes both.
const prefix = 'host/'
export const installHostUid = (key?: string) => key?.startsWith(prefix) ? key.slice(prefix.length) : undefined
