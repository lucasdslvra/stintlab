import { expect, test } from 'vitest'
import type { Binding } from './api'
import { bind } from './components/WheelButtons'

test('un bouton ne sert qu’à une question, et inversement', () => {
  const button = (number: number) => ({ device: '046d:c24f', number })
  let buttons: Binding[] = []
  buttons = bind(buttons, 'fuel', button(3))
  buttons = bind(buttons, 'tyres', button(4))
  expect(buttons).toHaveLength(2)
  buttons = bind(buttons, 'gaps', button(3))
  expect(buttons.map((b) => b.question)).toEqual(['tyres', 'gaps'])
  buttons = bind(buttons, 'gaps', button(8))
  expect(buttons.map((b) => b.button.number)).toEqual([4, 8])
  // Le même numéro sur un autre boîtier est un autre bouton.
  buttons = bind(buttons, 'fuel', { device: '0eb7:0e03', number: 8 })
  expect(buttons).toHaveLength(3)
})
