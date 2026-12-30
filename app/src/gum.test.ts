import { expect, test } from 'vitest'
import { gumOf } from './gum'

test('reconnaît le type d’un pneu à un mot entier', () => {
  const names = {
    'Slick Soft (S)': 'soft', 'Slick Medium (M)': 'medium', 'Pirelli SuperSoft': 'soft', 'Pneu dur': 'hard',
    'Wet (W)': 'wet', 'Intermédiaire': 'inter', 'Semislicks (SM)': 'semi', 'Street 90s': 'road', Slicks: 'slick',
  }
  expect(Object.fromEntries(Object.keys(names).map((n) => [n, gumOf(n)]))).toEqual(names)
})

test('ne devine rien quand le nom ne dit rien', () => {
  for (const name of ['', 'XR-7 v2 FINAL', 'International', 'Hardcore', 'Soft/Medium', 'P7'])
    expect([name, gumOf(name)]).toEqual([name, 'other'])
})
