import { useMemo } from 'react'
import type uPlot from 'uplot'
import type { Excursion } from '../api'
import { Plot, type Band, type Pin } from './Plot'

interface Lane {
  label: string
  data: uPlot.AlignedData
  height: number
}

interface Props {
  /** Les abscisses de chaque ligne vont de 0 à 1. */
  lanes: Lane[]
  /** Repères sous les courbes, à une place du tour entre 0 et 1. */
  corners: { label: string; at: number; on?: boolean }[]
  bands?: Band[]
  pins?: Pin[]
  offs?: Excursion[]
}

const WHOLE: [number, number] = [0, 1]
const NONE: Band[] = []

/** Place libre autour d'un repère, jusqu'au plus proche. */
const room = (corners: Props['corners'], i: number) =>
  Math.min(...corners.map((c, j) => (j === i ? 1 : Math.abs(c.at - corners[i]!.at))))

/** Un tour complet d'un seul coup d'œil. */
export function LapStrip({ lanes, corners, bands = NONE, pins, offs }: Props) {
  const marks = useMemo(() => corners.map((c) => c.at), [corners])
  return (
    <div className="border border-line bg-panel">
      {lanes.map(({ label, data, height }) => (
        <div key={label} className="relative border-b border-line">
          <span className="absolute top-0.5 left-2 z-1 bg-panel px-1 text-sm text-muted">{label}</span>
          <Plot {...{ data, height, bands, offs, marks, pins }} range={WHOLE} />
        </div>
      ))}
      <div className="relative h-6 text-sm leading-6 text-muted" aria-hidden>
        {corners.map(({ label, at, on }, i) => (
          <span
            key={label}
            className={`absolute -translate-x-1/2 truncate ${on ? 'font-semibold text-link' : ''}`}
            // Un nom ne déborde pas sur ses voisins. Un numéro tient toujours.
            style={{ left: `${at * 100}%`, maxWidth: label.length > 2 ? `${room(corners, i) * 100}%` : undefined }}
          >
            {label}
          </span>
        ))}
      </div>
    </div>
  )
}
