import { expect, test } from 'vitest'
import { delta, gear, lapTime, num, sectionAt, seconds } from './format'

test('écrit les chronos à la française', () => {
  expect(lapTime(109_871)).toBe('1:49,871')
  expect(lapTime(60_005)).toBe('1:00,005')
  expect(lapTime(0)).toBe('0:00,000')
  expect(seconds(38_204)).toBe('38,204')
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
