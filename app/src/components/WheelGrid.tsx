import type { ReactNode } from 'react'
import { WHEELS } from '../pressures'
import { inUnit, unit } from '../units'
import { Car } from './Car'

interface Props {
  /** Pression de chaque pneu en psi, `null` si elle est inconnue. */
  pressures: (number | null)[]
  /** Pneus hors de leur cible. */
  off?: (wheel: number) => boolean
  /** Sous la pression. */
  children: (wheel: number) => ReactNode
}

/** Les quatre pneus autour de la voiture. */
export function WheelGrid({ pressures, off, children }: Props) {
  const wheel = (i: number) => (
    <div>
      <div className="text-sm whitespace-nowrap text-muted">{WHEELS[i]}</div>
      <div className="whitespace-nowrap tabular-nums">
        <span className={`text-lg leading-snug font-medium ${off?.(i) ? 'text-warn' : ''}`}>
          {pressures[i] == null ? '–' : inUnit('pressure', pressures[i])}
        </span>{' '}
        {unit('pressure')}
      </div>
      <div className="text-sm whitespace-nowrap text-muted tabular-nums">{children(i)}</div>
    </div>
  )
  return (
    <div className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] gap-2.5 py-2.5">
      <div className="flex flex-col justify-between py-2.5 text-right">
        {wheel(0)}
        {wheel(2)}
      </div>
      <Car />
      <div className="flex flex-col justify-between py-2.5">
        {wheel(1)}
        {wheel(3)}
      </div>
    </div>
  )
}
