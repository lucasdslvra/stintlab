import { day, lapTime } from '../format'

export interface TrendPoint {
  id: number
  at: number
  ms: number
}

const [WIDTH, HEIGHT, MARGIN] = [760, 130, 12]

interface Props {
  points: TrendPoint[]
  selected: number | null
  onSelect: (id: number) => void
}

/** Meilleur tour de chaque séance, de la plus ancienne à la plus récente. */
export function Trend({ points, selected, onSelect }: Props) {
  const times = points.map((p) => p.ms)
  const [low, high] = [Math.min(...times), Math.max(...times)]
  const x = (i: number) => MARGIN + (i / (points.length - 1)) * (WIDTH - 2 * MARGIN)
  // Plus bas = plus rapide.
  const y = (ms: number) => HEIGHT - MARGIN - ((ms - low) / Math.max(1, high - low)) * (HEIGHT - 2 * MARGIN)
  return (
    <figure>
      <div className="flex gap-3">
        <div className="flex flex-col justify-between py-1 text-sm text-muted tabular-nums">
          <span>{lapTime(high)}</span>
          {high > low && <span>{lapTime(low)}</span>}
        </div>
        <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} className="min-w-0 flex-1 border-b border-line" role="group" aria-label="Meilleur tour de chaque séance">
          <polyline points={points.map((p, i) => `${x(i)},${y(p.ms)}`).join(' ')} fill="none" className="stroke-dim" strokeWidth={1.5} strokeLinejoin="round" />
          {points.map((p, i) => (
            <circle
              key={p.id}
              cx={x(i)}
              cy={y(p.ms)}
              r={p.id === selected ? 6 : 4.5}
              strokeWidth={2}
              className={`cursor-pointer ${p.ms === low ? 'fill-good stroke-good' : p.id === selected ? 'fill-lap stroke-lap' : 'fill-panel stroke-lap'}`}
              onClick={() => onSelect(p.id)}
            >
              <title>{`${day(p.at)}, ${lapTime(p.ms)}`}</title>
            </circle>
          ))}
        </svg>
      </div>
      <figcaption className="hint mt-1 text-sm flex justify-between pl-20">
        <span>{day(points[0]!.at)}</span>
        <span>{day(points.at(-1)!.at)}</span>
      </figcaption>
    </figure>
  )
}
