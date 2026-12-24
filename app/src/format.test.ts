import { expect, test } from 'vitest'
import type { Corner, Defect } from './api'
import { delta, describePhase, gear, headline, lapTime, num, sectionAt, seconds } from './format'

test('écrit les chronos à la française', () => {
  expect(lapTime(109_871)).toBe('1:49,871')
  expect(lapTime(60_005)).toBe('1:00,005')
  expect(lapTime(0)).toBe('0:00,000')
  expect(seconds(38_204)).toBe('38,204')
  expect(num(-0.3)).toBe('0')
  expect(num(-3.25, 1)).toMatch(/^−3,[23]$/)
})

test('signe les écarts', () => {
  expect(delta(31)).toBe('+0,031')
  expect(delta(-120)).toBe('−0,120')
  expect(delta(0)).toBe('0,000')
})

test('nomme les rapports', () => {
  expect([-1, 0, 4].map(gear)).toEqual(['R', 'N', '4'])
})

test('trouve le virage, même à cheval sur la ligne', () => {
  const sections = [
    { name: 'Rettilineo', start: 0.912, end: 0.087 },
    { name: 'San Donato', start: 0.107, end: 0.157 },
  ]
  expect(sectionAt(sections, 0.95)).toBe('Rettilineo')
  expect(sectionAt(sections, 0.01)).toBe('Rettilineo')
  expect(sectionAt(sections, 0.12)).toBe('San Donato')
  expect(sectionAt(sections, 0.5)).toBe('Ligne droite')
  expect(sectionAt([], 0.5)).toBeNull()
})

test('résume le défaut le plus répandu', () => {
  const corner = (number: number, defect: Partial<Defect> | null): Corner => ({
    number, name: null, side: 'left', apex: 0, passes: [], loss_ms: 100, phases: [], slips: [],
    defect: defect && {
      behaviour: 'understeer', phase: 'middle', excess: 0.2, laps: 5, origin: 'setup',
      confidence: 'high', ...defect,
    },
  })
  expect(headline([corner(1, null)])).toBe('Rien ne ressort côté voiture.')
  expect(headline([corner(1, { origin: 'driver' })])).toBe('Rien ne ressort côté voiture.')
  expect(headline([corner(1, {}), corner(2, {}), corner(3, { behaviour: 'oversteer' })])).toBe(
    'L’avant glisse au milieu de 2 virages.',
  )
  expect(headline([corner(3, { behaviour: 'oversteer', phase: 'exit' })])).toBe(
    'L’arrière glisse en sortie d’un virage.',
  )
})

test('décrit une phase', () => {
  expect(describePhase(null)).toMatch(/^Pas assez/)
  expect(describePhase(0.05)).toMatch(/^La voiture suit/)
  expect(describePhase(0.224)).toContain('22\u00a0% de plus')
  expect(describePhase(-0.3)).toContain('30\u00a0% de moins')
})
