import { useCallback, useMemo, useState } from 'react'
import type uPlot from 'uplot'
import type { Analysis, Corner, Excursion, LapTrace, Mark } from '../api'
import { delta, gear, num, PHASE } from '../format'
import { Plot, type Band, type Pin } from './Plot'
import { amount } from '../units'

type Values = (lap: LapTrace, reference: LapTrace) => number[]

interface Curve {
  id: string
  label: string
  values: Values
  read: (value: number) => string
  scale?: [number, number]
  stepped?: boolean
  /** L'écart compare déjà les deux tours : une seule courbe. */
  single?: boolean
}

const percent = (v: number) => `${num(v * 100)} %`

const CURVES: Curve[] = [
  { id: 'speed', label: 'Vitesse', values: (l) => l.speed, read: (v) => amount('speed', v) },
  {
    id: 'delta',
    label: 'Écart',
    values: (l, r) => l.time.map((t, i) => t - (r.time[i] ?? t)),
    read: (v) => `${delta(v)} s`,
    single: true,
  },
  { id: 'gas', label: 'Gaz', values: (l) => l.gas, read: percent, scale: [-0.05, 1.05] },
  { id: 'brake', label: 'Frein', values: (l) => l.brake, read: percent, scale: [-0.05, 1.05] },
  // Pas de valeur : l'unité du volant n'est pas connue avec certitude.
  { id: 'steer', label: 'Volant', values: (l) => l.steer, read: () => '' },
  { id: 'gear', label: 'Rapport', values: (l) => l.gear, read: (v) => gear(v), scale: [-0.5, 8.5], stepped: true },
  { id: 'rpm', label: 'Régime', values: (l) => l.rpm, read: (v) => `${num(v)} tr/min` },
  { id: 'g_lat', label: 'G latéral', values: (l) => l.g_lat, read: (v) => `${num(v, 1)} g` },
]
const SHOWN = ['speed', 'gas', 'brake', 'steer']
const NO_MARKS: Mark[] = []
const TOTAL_HEIGHT = 420
/** Mètres affichés avant et après le virage. */
const MARGIN = 50

interface Props {
  analysis: Analysis
  lap: LapTrace
  reference: LapTrace | null
  /** Virage agrandi, ou `null` pour le tour complet. */
  corner: Corner | null
  marks?: Mark[]
  /** Légende des deux tours, par défaut leur numéro. */
  names?: [lap: string, reference: string]
}

export function Curves({ analysis, lap, reference, corner, marks = NO_MARKS, names }: Props) {
  const [shown, setShown] = useState(SHOWN)
  const [index, setIndex] = useState<number | null>(null)
  const { length, path } = analysis
  const count = path.length

  const metres = useMemo(() => path.map((_, i) => (i / count) * length), [path, count, length])
  const { range, bands } = useMemo(() => view(corner, length), [corner, length])
  const pins = useMemo(
    () => marks.map((m) => ({ at: m.pos * length, on: m.lap === lap.number })),
    [marks, length, lap],
  )
  const offs = useMemo(() => lap.off.map((o) => ({ from: o.from * length, to: o.to * length })), [lap, length])
  const onCursor = useCallback((i: number | null) => setIndex(i), [])

  const curves = CURVES.filter((c) => shown.includes(c.id) && (reference || !c.single))
  const height = Math.max(64, Math.round(TOTAL_HEIGHT / Math.max(1, curves.length)))
  const toggle = (id: string) =>
    setShown((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]))

  return (
    <div className="flex flex-col gap-3">
      <div role="group" aria-label="Courbes affichées" className="flex flex-wrap items-center gap-1">
        <span className="hint mr-1.5">Courbes</span>
        {CURVES.map((c) => (
          <button
            key={c.id}
            className="chip"
            aria-pressed={shown.includes(c.id)}
            disabled={c.single && !reference}
            onClick={() => toggle(c.id)}
          >
            {c.label}
          </button>
        ))}
      </div>
      <div className="flex flex-wrap gap-6 text-sm text-muted">
        <Legend color="bg-lap" text={names?.[0] ?? `Tour ${lap.number}`} />
        {reference && <Legend color="bg-reference" text={names?.[1] ?? `Tour ${reference.number}`} />}
        {pins.some((p) => p.at >= range[0] && p.at <= range[1]) && (
          <Legend color="bg-mark" text="Tes repères, plus pâles s’ils viennent d’un autre tour" />
        )}
        {offs.some((o) => o.from <= range[1] && Math.max(o.from, o.to) >= range[0]) && (
          <Legend color="bg-loss" text="Hors piste" />
        )}
        <span className="ml-auto tabular-nums">
          {index === null ? 'Survole une courbe pour lire les valeurs' : `${num(metres[index] ?? 0)} m`}
        </span>
      </div>
      {curves.length > 0 && (
        <div>
          {corner && <PhaseBar corner={corner} length={length} range={range} />}
          <div className="rounded-[3px] border border-line bg-panel">
            {curves.map((curve) => (
              <Row
                key={curve.id}
                {...{ curve, lap, reference, metres, range, bands, pins, offs, height, index, onCursor }}
              />
            ))}
          </div>
        </div>
      )}
      {curves.length === 0 && <p className="hint">Choisis au moins une courbe.</p>}
    </div>
  )
}

const GRID = 'grid grid-cols-[104px_minmax(0,1fr)]'

interface RowProps {
  curve: Curve
  lap: LapTrace
  reference: LapTrace | null
  metres: number[]
  range: [number, number]
  bands: Band[]
  pins: Pin[]
  offs: Excursion[]
  height: number
  index: number | null
  onCursor: (index: number | null) => void
}

function Row({ curve, lap, reference, metres, range, bands, pins, offs, height, index, onCursor }: RowProps) {
  const data = useMemo((): uPlot.AlignedData => {
    const main = curve.values(lap, reference ?? lap)
    return reference && !curve.single
      ? [metres, main, curve.values(reference, reference)]
      : [metres, main]
  }, [curve, lap, reference, metres])
  const value = index === null ? undefined : data[1]?.[index]
  const other = index === null ? undefined : data[2]?.[index]
  return (
    <div className={`${GRID} border-b border-line last:border-b-0`}>
      <div className="border-r border-line px-2 py-1 leading-snug tabular-nums">
        <div className="hint text-sm">{curve.label}</div>
        <b>{value == null ? '' : curve.read(value)}</b>
        <div className="text-sm text-reference">{other == null ? '' : curve.read(other)}</div>
      </div>
      <Plot
        {...{ data, range, bands, pins, offs, height, onCursor }}
        scale={curve.scale}
        stepped={curve.stepped}
      />
    </div>
  )
}

export function Legend({ color, text }: { color: string; text: string }) {
  return (
    <span className="inline-flex items-center gap-2">
      <span className={`key ${color}`} aria-hidden />
      {text}
    </span>
  )
}

function PhaseBar({ corner, length, range }: { corner: Corner; length: number; range: [number, number] }) {
  const width = range[1] - range[0]
  return (
    <div className={GRID}>
      <span className="hint px-2 text-sm">Phases</span>
      <div className="relative h-6 text-sm leading-6">
        {corner.phases.map(({ phase, start, end }) => {
          const from = Math.max(range[0], start * length)
          const to = Math.min(range[1], end * length)
          if (to <= from) return null
          return (
            <span
              key={phase}
              title={PHASE[phase]}
              className={`absolute inset-y-0 truncate px-1 text-center ${phase === corner.defect?.phase ? 'bg-warn-soft font-medium text-warn-ink' : 'bg-raised text-muted'}`}
              style={{
                left: `${((from - range[0]) / width) * 100}%`,
                width: `calc(${((to - from) / width) * 100}% - 2px)`,
              }}
            >
              {PHASE[phase]}
            </span>
          )
        })}
      </div>
    </div>
  )
}

function view(corner: Corner | null, length: number): { range: [number, number]; bands: Band[] } {
  const first = corner?.phases[0]
  const last = corner?.phases.at(-1)
  if (!corner || !first || !last) return { range: [0, length], bands: [] }
  // Un virage à cheval sur la ligne est coupé : on montre le côté de la corde.
  const from = Math.max(0, first.start * length - MARGIN)
  const to = Math.min(length, last.end * length + MARGIN)
  const bad = corner.phases.find((p) => p.phase === corner.defect?.phase)
  return {
    range: [from, to],
    bands: bad ? [{ from: bad.start * length, to: bad.end * length, color: '#e3a23b24' }] : [],
  }
}
