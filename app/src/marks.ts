import type { Corner } from './api'

/** Le dernier virage abordé à cet endroit : on appuie souvent après coup. */
export function cornerAt(corners: Corner[], pos: number): Corner | null {
  const since = (c: Corner) => (((pos - c.phases[0]!.start) % 1) + 1) % 1
  return corners.reduce<Corner | null>((near, c) => (near && since(near) <= since(c) ? near : c), null)
}
