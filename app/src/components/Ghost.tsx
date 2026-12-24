import { useEffect, useState } from 'react'
import type { Analysis, LapTrace } from '../api'
import { gear, lapTime, num } from '../format'
import { placeAt, timeAt } from '../replay'
import { inUnit, unit } from '../units'
import { CircuitMap } from './CircuitMap'
import { Figure } from './Gauges'

const SPEEDS = [1, 2, 5]
/** Un écart plus petit ne se voit pas. */
const EVEN_MS = 10

interface Props {
  analysis: Analysis
  lap: LapTrace
  reference: LapTrace
  selected: number
  onSelect: (corner: number) => void
}

export function Ghost({ analysis, lap, reference, selected, onSelect }: Props) {
  const [clock, setClock] = useState(0)
  const [playing, setPlaying] = useState(false)
  const [speed, setSpeed] = useState(1)
  const end = Math.max(lap.time_ms, reference.time_ms)

  useEffect(() => {
    if (!playing) return
    let last = performance.now()
    let frame = requestAnimationFrame(function tick(now) {
      const step = (now - last) * speed
      last = now
      setClock((c) => Math.min(end, c + step))
      frame = requestAnimationFrame(tick)
    })
    return () => cancelAnimationFrame(frame)
  }, [playing, speed, end])

  const done = clock >= end
  const running = playing && !done
  const toggle = () => {
    if (done) setClock(0)
    setPlaying(!running)
  }
  const place = placeAt(lap, clock)
  const other = placeAt(reference, clock)
  // Au même endroit de la piste, pas au même instant.
  const gap = timeAt(lap, place) - timeAt(reference, place)
  return (
    <div className="flex flex-col gap-5">
      <CircuitMap
        analysis={analysis}
        selected={selected}
        tint={() => null}
        cars={[
          { at: other, className: 'fill-link' },
          { at: place, className: 'fill-accent' },
        ]}
        onSelect={(number) => {
          onSelect(number)
          const corner = analysis.corners.find((c) => c.number === number)
          const start = Math.max(0, corner?.phases[0]?.start ?? 0)
          setClock(timeAt(lap, start * analysis.path.length))
        }}
      />
      <div className="flex flex-wrap items-center gap-4">
        <button className="btn min-w-32" onClick={toggle}>
          {running ? 'Pause' : done ? 'Rejouer' : 'Lecture'}
        </button>
        <div role="group" aria-label="Vitesse de lecture" className="flex gap-2">
          {SPEEDS.map((s) => (
            <button key={s} className="chip" aria-pressed={s === speed} onClick={() => setSpeed(s)}>
              ×{s}
            </button>
          ))}
        </div>
        <input
          type="range"
          min={0}
          max={end}
          step={10}
          value={clock}
          aria-label="Moment du tour"
          aria-valuetext={lapTime(clock)}
          onChange={(e) => setClock(Number(e.target.value))}
          className="min-w-40 flex-1 accent-ink"
        />
        <span className="font-bold tabular-nums">{lapTime(clock)}</span>
      </div>
      <div className="flex flex-wrap gap-x-10 gap-y-4 border-t-2 border-ink pt-4">
        <Car color="bg-accent" lap={lap} place={place} />
        <Car color="bg-link" lap={reference} place={other} />
        <Figure
          label={Math.abs(gap) < EVEN_MS ? 'Côte à côte' : `Tour ${lap.number} ${gap < 0 ? 'en avance' : 'en retard'}`}
          value={num(Math.abs(gap) / 1000, 2)}
          unit="s"
        />
      </div>
      <p className="hint">Clique un virage sur le circuit pour commencer juste avant.</p>
    </div>
  )
}

function Car({ color, lap, place }: { color: string; lap: LapTrace; place: number }) {
  const i = Math.min(Math.floor(place), lap.speed.length - 1)
  return (
    <div className="flex gap-3">
      <span aria-hidden className={`mt-1 size-4 rounded-full border-2 border-ink ${color}`} />
      <Figure
        label={`Tour ${lap.number}, rapport ${gear(lap.gear[i]!)}`}
        value={inUnit('speed', lap.speed[i]!)}
        unit={unit('speed')}
        className="min-w-36"
      />
    </div>
  )
}
