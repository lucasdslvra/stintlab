import { useRef } from 'react'
import type { Live } from '../api'
import { gear, num } from '../format'
import { inUnit, unit } from '../units'

export function Gauges({ live, maxRpm }: { live: Live | null; maxRpm: number }) {
  const percent = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 100)
  return (
    <div className="flex flex-col justify-center gap-3.5">
      <div className="flex gap-7">
        <Figure label="Vitesse" value={live ? inUnit('speed', live.speed) : '–'} unit={unit('speed')} className="min-w-28" />
        <Figure label="Rapport" value={live ? gear(live.gear) : '–'} />
        <Figure label="Régime" value={live ? num(live.rpm) : '–'} unit="tr/min" />
      </div>
      <Bar label="Moteur" value={live && maxRpm > 0 ? percent(live.rpm / maxRpm) : 0} />
      <Bar label="Gaz" value={live ? percent(live.gas) : 0} accent />
      <Bar label="Frein" value={live ? percent(live.brake) : 0} />
      <Wheel steer={live?.steer ?? 0} />
    </div>
  )
}

interface FigureProps {
  label: string
  value: string
  unit?: string
  className?: string
}

export function Figure({ label, value, unit, className }: FigureProps) {
  return (
    <div className={className}>
      <div className="hint">{label}</div>
      <div className="text-[28px] leading-tight font-extrabold whitespace-nowrap tabular-nums">
        {value} {unit && <span className="text-[15px] font-normal">{unit}</span>}
      </div>
    </div>
  )
}

const ROW = 'grid grid-cols-[74px_minmax(0,1fr)_56px] items-center gap-2.5'

function Bar({ label, value, accent }: { label: string; value: number; accent?: boolean }) {
  return (
    <div className={ROW}>
      <span>{label}</span>
      <div className="relative h-3.5 bg-rule">
        <div
          className={`absolute inset-y-0 left-0 ${accent ? 'border-r-3 border-ink bg-accent' : 'bg-ink'}`}
          style={{ width: `${value}%` }}
        />
      </div>
      <b className="text-right tabular-nums">{value} %</b>
    </div>
  )
}

/**
 * L'unité du volant n'est pas documentée pour AC1 : la barre se cale sur le
 * plus grand braquage observé, sans afficher de valeur.
 */
function Wheel({ steer }: { steer: number }) {
  const widest = useRef(1)
  widest.current = Math.max(widest.current, Math.abs(steer))
  return (
    <div className={ROW}>
      <span>Volant</span>
      <div className="relative h-3.5 bg-rule">
        <span className="absolute -inset-y-1 left-1/2 w-0.5 bg-muted" />
        <span
          className="absolute -top-0.75 -ml-1 h-5 w-2 bg-ink"
          style={{ left: `${50 + (steer / widest.current) * 48}%` }}
        />
      </div>
    </div>
  )
}
