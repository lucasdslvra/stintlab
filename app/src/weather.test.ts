import { expect, test } from 'vitest'
import { alike, weatherGaps } from './weather'

const base = { air_temp: 24, road_temp: 31, grip: 0.98, wind: 5 }

test('compare les conditions de deux stints', () => {
  expect(alike(base, { air_temp: 27, road_temp: 35, grip: 0.985, wind: 12 })).toBe(true)
  expect(weatherGaps(base, { ...base, road_temp: 37 })).toEqual(['piste à 31 °C, puis 37 °C'])
  expect(weatherGaps(base, { air_temp: 30, road_temp: 31, grip: 0.95, wind: 30 })).toHaveLength(3)
})

test('ignore l’adhérence et le vent des anciens stints', () => {
  expect(alike(base, { ...base, grip: 0, wind: 0 })).toBe(true)
  expect(alike({ ...base, wind: 30 }, { ...base, grip: 0, wind: 0 })).toBe(true)
})
