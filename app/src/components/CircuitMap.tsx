import { useMemo } from 'react'
import type { Analysis, Corner, Excursion, Mark } from '../api'
import { cornerName } from '../format'

interface Props {
  analysis: Analysis
  selected: number
  onSelect: (corner: number) => void
  /** Couleur de chaque virage. Par défaut, orange là où la voiture glisse. */
  tint?: (corner: Corner) => Tint | null
  marks?: Mark[]
  /** Sorties de piste, en rouge. */
  offs?: Excursion[]
  /** Voitures à dessiner, à une place entre 0 et `path.length`. */
  cars?: { at: number; className: string }[]
}

export type Tint = 'slide' | 'gain' | 'loss'
const TINTS: Record<Tint, { line: string; marker: string }> = {
  slide: { line: 'stroke-warn', marker: 'border-warn text-warn' },
  gain: { line: 'stroke-good', marker: 'border-good text-good' },
  loss: { line: 'stroke-loss', marker: 'border-loss text-loss' },
}
const markerColor = (tint: Tint | null) =>
  tint ? TINTS[tint].marker : 'border-edge text-muted group-hover:border-ink group-hover:text-ink'
const slides = (corner: Corner): Tint | null => (corner.defect?.origin === 'setup' ? 'slide' : null)

export function CircuitMap({ analysis: { path, corners }, selected, onSelect, tint = slides, offs = [], marks = [], cars = [] }: Props) {
  const drawing = useMemo(() => {
    const xs = path.map((p) => p.x)
    const zs = path.map((p) => p.z)
    const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)]
    const pad = Math.max(x1 - x0, z1 - z0) * 0.08
    const box = { x: x0 - pad, z: z0 - pad, w: x1 - x0 + 2 * pad, h: z1 - z0 + 2 * pad }
    const point = (i: number) => path[((i % path.length) + path.length) % path.length]!
    const line = (from: number, to: number) => {
      const points = []
      for (let i = from; i <= to; i += 2) points.push(`${point(i).x.toFixed(1)},${point(i).z.toFixed(1)}`)
      return points.join(' ')
    }
    const marker = (corner: Corner) => {
      // La pastille se place à l'extérieur du virage, hors de la piste.
      const i = Math.round(corner.apex * path.length)
      const [a, b, c] = [point(i - 3), point(i), point(i + 3)]
      const run = Math.hypot(c.x - a.x, c.z - a.z) || 1
      const out = (corner.side === 'right' ? 1 : -1) * pad * 0.55
      const x = b.x + ((c.z - a.z) / run) * out
      const z = b.z - ((c.x - a.x) / run) * out
      return { left: `${((x - box.x) / box.w) * 100}%`, top: `${((z - box.z) / box.h) * 100}%` }
    }
    const car = (at: number) => {
      const [a, b, part] = [point(Math.floor(at)), point(Math.floor(at) + 1), at % 1]
      return { cx: a.x + (b.x - a.x) * part, cy: a.z + (b.z - a.z) * part }
    }
    const size = Math.max(box.w, box.h * 2)
    // Trait en travers de la piste, sur la ligne de départ.
    const [a, b] = [point(0), point(1)]
    const run = Math.hypot(b.x - a.x, b.z - a.z) || 1
    const [nx, nz] = [(-(b.z - a.z) / run) * size * 0.011, ((b.x - a.x) / run) * size * 0.011]
    const start = { x1: a.x - nx, y1: a.z - nz, x2: a.x + nx, y2: a.z + nz }
    return { box, outline: line(0, path.length - 1), start, line, marker, car, size }
  }, [path])

  const { box, outline, start, line, marker, car, size } = drawing
  const n = path.length
  return (
    <div className="relative mx-auto w-full" style={{ aspectRatio: box.w / box.h, maxWidth: 480 * (box.w / box.h) }}>
      <svg
        viewBox={`${box.x} ${box.z} ${box.w} ${box.h}`}
        className="absolute inset-0 size-full"
        fill="none"
        strokeLinejoin="round"
        aria-hidden
      >
        <polygon points={outline} className="stroke-track" strokeWidth={size * 0.0095} />
        <line {...start} className="stroke-ink" strokeWidth={size * 0.0032} />
        {corners.map((c) => {
          const color = tint(c)
          return (
            color && (
              <polyline
                key={c.number}
                points={line(
                  Math.round(c.phases[0]!.start * n),
                  Math.round(c.phases.at(-1)!.end * n),
                )}
                className={TINTS[color].line}
                strokeWidth={size * 0.0095}
              />
            )
          )
        })}
        {offs.map(({ from, to }) => {
          const first = Math.round(from * n)
          // Une sortie très courte doit rester visible.
          const last = Math.max(Math.round(to * n), first + 6)
          return <polyline key={from} points={line(first, last)} className="stroke-loss" strokeWidth={size * 0.0095} />
        })}
        {marks.map(({ id, pos }) => (
          <circle key={id} {...car(pos * n)} r={size * 0.0095} strokeWidth={size * 0.0032} className="fill-mark stroke-ground" />
        ))}
        {cars.map(({ at, className }) => (
          <circle key={className} {...car(at)} r={size * 0.0095} strokeWidth={size * 0.0032} className={`stroke-ground ${className}`} />
        ))}
      </svg>
      {corners.map((c) => (
        <button
          key={c.number}
          aria-label={`Virage ${c.number}, ${cornerName(c)}`}
          title={cornerName(c)}
          aria-pressed={c.number === selected}
          onClick={() => onSelect(c.number)}
          style={marker(c)}
          className="group absolute grid size-8 -translate-1/2 place-items-center"
        >
          <span
            className={`grid h-5 min-w-5.5 place-items-center rounded-[3px] border px-1 text-sm leading-none font-medium ${c.number === selected ? 'border-accent bg-accent text-white' : `bg-ground ${markerColor(tint(c))}`}`}
          >
            {c.number}
          </span>
        </button>
      ))}
    </div>
  )
}
