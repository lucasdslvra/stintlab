import type { Tyre } from '../api'
import { Car } from './Car'
import { amount, inUnit, unit } from '../units'

const NAMES = ['Avant gauche', 'Avant droit', 'Arrière gauche', 'Arrière droit']

export function Tyres({ tyres }: { tyres: Tyre[] | null }) {
  const corner = (index: number) => {
    const tyre = tyres?.[index]
    const left = index % 2 === 0
    return (
      <div className={left ? 'text-right' : 'text-left'}>
        <div className="text-sm whitespace-nowrap">{NAMES[index]}</div>
        <div className="tabular-nums">
          <span className="text-[23px] font-extrabold">{tyre ? inUnit('pressure', tyre.pressure) : '–'}</span> {unit('pressure')}
        </div>
        <div className="text-sm text-muted tabular-nums">
          {tyre ? `${inUnit('temp', tyre.inner)} / ${inUnit('temp', tyre.middle)} / ${amount('temp', tyre.outer)}` : '–'}
        </div>
        <div className="text-sm text-muted tabular-nums">
          {tyre ? `cœur ${amount('temp', tyre.core)}` : '–'}
        </div>
      </div>
    )
  }
  return (
    <section>
      <h2 className="h2 mb-2.5">Pneus en direct</h2>
      <div className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] gap-3">
        <div className="flex flex-col justify-between py-3">
          {corner(0)}
          {corner(2)}
        </div>
        <Car />
        <div className="flex flex-col justify-between py-3">
          {corner(1)}
          {corner(3)}
        </div>
      </div>
      <p className="hint mt-2 text-center">Températures : intérieur / milieu / extérieur.</p>
    </section>
  )
}
