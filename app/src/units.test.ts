import { afterEach, expect, test, vi } from 'vitest'

afterEach(() => vi.unstubAllGlobals())

test('garde les unités du jeu par défaut, puis celles choisies', async () => {
  const kept = new Map<string, string>()
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => kept.set(key, value),
  })
  const { amount, setUnit, tempGap } = await import('./units')
  expect(amount('pressure', 27.5)).toBe('27,5 psi')
  setUnit('pressure', 'bar')
  setUnit('temp', '°F')
  expect(amount('pressure', 27.5)).toBe('1,90 bar')
  expect(amount('temp', 100)).toBe('212 °F')
  expect(tempGap(10)).toBe('18 °F')

  vi.resetModules()
  const again = await import('./units')
  expect(again.unit('pressure')).toBe('bar')
  expect(again.unit('speed')).toBe('km/h')
})
