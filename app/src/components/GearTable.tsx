import type { Gearing } from '../api'
import { num } from '../format'
import { amount } from '../units'

/** Temps au rupteur par tour qui coûte vraiment, en ms. */
const LIMITER_MS = 200

const VERDICT: Record<NonNullable<Gearing['top']>, { title: string; text: string; fix: string }> = {
  fine: {
    title: 'La boîte va bien pour ce circuit.',
    text: 'Le dernier rapport amène le moteur près de son régime maxi au bout de la ligne droite.',
    fix: '',
  },
  too_short: {
    title: 'Boîte trop courte.',
    text: 'Le moteur bute au rupteur avant la fin de la ligne droite.',
    fix: 'Allonge le pont ou le dernier rapport.',
  },
  too_long: {
    title: 'Boîte trop longue.',
    text: 'Le moteur n’atteint jamais son régime maxi dans le dernier rapport utilisé.',
    fix: 'Raccourcis le pont ou ce rapport pour mieux accélérer.',
  },
}

interface Props {
  gearing: Gearing | null
  /** `null` si on ne sait pas si la boîte se règle. */
  adjustable: boolean | null
}

export function GearTable({ gearing, adjustable }: Props) {
  if (!gearing) return <p>Le régime maxi de cette voiture est inconnu : la boîte ne peut pas être jugée.</p>
  const { title, text, fix } = gearing.top
    ? VERDICT[gearing.top]
    : {
        title: 'Impossible de juger la boîte.',
        text: 'Aucun rapport n’approche le régime maxi annoncé par le jeu. Soit il est faux pour cette voiture, soit tu passes tes vitesses plus tôt.',
        fix: '',
      }
  const advice = !fix || adjustable ? fix : adjustable === null ? `Si la boîte se règle : ${fix.charAt(0).toLowerCase()}${fix.slice(1)}` : 'La boîte de cette voiture ne se règle pas.'
  return (
    <div>
      <h2 className="h2">{title}</h2>
      <p className="mt-1 mb-4 max-w-2xl">
        {text} {advice}
      </p>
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
