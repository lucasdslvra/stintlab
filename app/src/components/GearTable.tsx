import type { Gearing } from '../api'
import { num } from '../format'
import { amount } from '../units'

/** Temps au rupteur par tour qui coûte vraiment, en ms. */
const LIMITER_MS = 200

const VERDICT: Record<Gearing['top'], { title: string; text: string }> = {
  fine: {
    title: 'La boîte va bien pour ce circuit.',
    text: 'Le dernier rapport amène le moteur près de son régime maxi au bout de la ligne droite.',
  },
  too_short: {
    title: 'Boîte trop courte.',
    text: 'Le moteur bute au rupteur avant la fin de la ligne droite. Allonge le pont ou le dernier rapport.',
  },
  too_long: {
    title: 'Boîte trop longue.',
    text: 'Le moteur n’atteint jamais son régime maxi dans le dernier rapport. Raccourcis le pont ou ce rapport pour mieux accélérer.',
  },
}

export function GearTable({ gearing }: { gearing: Gearing | null }) {
  if (!gearing) return <p>Le régime maxi de cette voiture est inconnu : la boîte ne peut pas être jugée.</p>
  const { title, text } = VERDICT[gearing.top]
  return (
    <div>
      <h2 className="h2">{title}</h2>
      <p className="mt-1 mb-4 max-w-2xl">{text}</p>
      <table className="table">
        <thead>
          <tr>
            {['Rapport', 'Vitesse maxi', 'Régime maxi', 'Régime après passage', 'Au rupteur, par tour'].map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {gearing.gears.map((g) => (
            <tr key={g.gear}>
              <td className="font-bold">{g.gear}</td>
              <td>{amount('speed', g.top_speed)}</td>
              <td>{num(g.top_rpm)} tr/min</td>
              <td>{g.next_rpm === null ? '–' : `${num(g.next_rpm)} tr/min`}</td>
              <td>
                {g.limiter_ms >= LIMITER_MS ? (
                  <b className="tag bg-accent">{num(g.limiter_ms / 1000, 1)} s</b>
                ) : (
                  `${num(g.limiter_ms / 1000, 1)} s`
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="hint mt-3">Régime maxi du moteur : {num(gearing.max_rpm)} tr/min.</p>
    </div>
  )
}
