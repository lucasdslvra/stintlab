import { expect, test } from 'vitest'
import type { Analysis, Setting } from './api'
import { coldPressures, missing, unready } from './pressures'

const ideal = { front: 27, rear: 26 }
const stint = (hot: number[], rising: number | null = 0.1, laps = 3) =>
  ({ laps: Array(laps), tyres: hot.map((pressure) => ({ pressure, rising })) }) as unknown as Analysis
const setting = (id: string, axle: string, side: string | null, extra: object = {}) =>
  ({ id, kind: 'pressure', axle, side, value: 0, scale: null, range: { min: 15, max: 30, step: 1 }, ...extra }) as unknown as Setting
const four = [setting('LF', 'front', 'left'), setting('RF', 'front', 'right'), setting('LR', 'rear', 'left'), setting('RR', 'rear', 'right')]
const used = { LF: 20, RF: 20, LR: 19, RR: 19 }

test('donne la pression à mettre au stand', () => {
  const gaps = missing(stint([28.6, 27.2, 24.8, 26]), ideal)
  const cold = coldPressures(gaps, four, used)!
  expect(cold.map((c) => [c.from, c.to])).toEqual([[20, 18], [20, 20], [19, 20], [19, 19]])
  expect(cold.some((c) => c.short)).toBe(false)
})

test('respecte le pas et les limites de la voiture', () => {
  const clicks = four.map((s) => ({ ...s, range: { min: 0, max: 10, step: 1 }, scale: { offset: 15, factor: 0.5 } }))
  const cold = coldPressures([1, -1, 9, 0], clicks, { LF: 4, RF: 1, LR: 4, RR: 4 })!
  expect(cold.map((c) => [c.to, c.short])).toEqual([[6, false], [0, true], [10, true], [4, false]])
})

test('ne propose rien quand une donnée manque', () => {
  expect(coldPressures([0, 0, 0, 0], four, {})).toBeNull()
  expect(coldPressures([0, 0, 0, 0], four.map((s) => ({ ...s, range: null })), used)).toBeNull()
  expect(unready(stint([27, 27, 26, 26]), ideal)).toBeNull()
  expect(unready(stint([27, 27, 26, 26]), null)).toBe('ideal')
  expect(unready(stint([27, 27, 26, 26], 0.1, 2), ideal)).toBe('laps')
  expect(unready(stint([27, 27, 26, 26], 0.8), ideal)).toBe('warming')
})
