// Use the primary input so a narrow desktop window keeps desktop defaults.
export const touchDevice = () => matchMedia('(pointer: coarse)').matches
