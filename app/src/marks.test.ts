import { expect, test } from 'vitest'
import type { Corner } from './api'
import { cornerAt } from './marks'

const corner = (number: number, start: number) => ({ number, phases: [{ phase: 'entry', start, end: start + 0.1 }] }) as Corner

test('un repère revient au dernier virage abordé', () => {
  const corners = [corner(1, 0.1), corner(2, 0.6)]
  const at = (pos: number) => cornerAt(corners, pos)?.number
  expect(at(0.1)).toBe(1)
  expect(at(0.5)).toBe(1)
  expect(at(0.7)).toBe(2)
  // Juste après la ligne, c'est encore le dernier virage du tour d'avant.
  expect(at(0.05)).toBe(2)
  // Un virage à cheval sur la ligne commence avant 0.
  expect(cornerAt([corner(1, -0.02), corner(2, 0.6)], 0.99)?.number).toBe(1)
  expect(cornerAt([], 0.5)).toBeNull()
})
