import type { Corner, Ideal } from '../api'
import { cornerName, lapTime, num, seconds } from '../format'

/** En dessous, les secteurs réussis sont déjà tous dans le même tour. */
const NOTICEABLE_MS = 10

interface Props {
  ideal: Ideal
  corners: Corner[]
  onSelect: (corner: number) => void
}

export function IdealLap({ ideal: { time_ms, gain_ms, sectors }, corners, onSelect }: Props) {
  return (
    <div>
      <h2 className="h2">Tour idéal : {lapTime(time_ms)}</h2>
      <p className="hint mt-0.5 mb-2.5">
        {gain_ms < NOTICEABLE_MS
          ? 'Ton meilleur tour réunit déjà tes meilleurs secteurs.'
          : `Tes meilleurs secteurs mis bout à bout, ${num(gain_ms / 1000, 2)} s de mieux que ton meilleur tour.`}
      </p>
      <table className="table">
        <thead>
          <tr>
            {['Secteur', 'Meilleur temps', 'Réussi au tour', 'À gagner', 'Où'].map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {sectors.map((s, i) => (
            <tr key={i}>
              <td className="font-bold">{i + 1}</td>
              <td>{seconds(s.time_ms)}</td>
              <td>{s.lap}</td>
              <td>{s.gain_ms < NOTICEABLE_MS ? '–' : <b>{num(s.gain_ms / 1000, 2)} s</b>}</td>
              <td>
                {s.gain_ms >= NOTICEABLE_MS &&
                  corners
                    .filter((c) => s.corners.includes(c.number))
                    .map((c) => (
                      <button key={c.number} className="mr-3 underline underline-offset-3" onClick={() => onSelect(c.number)}>
                        {cornerName(c)}
                      </button>
                    ))}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
