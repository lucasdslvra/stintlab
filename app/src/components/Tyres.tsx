import type { Tyre } from '../api'
import { inUnit, unit } from '../units'
import { WheelGrid } from './WheelGrid'

export function Tyres({ tyres }: { tyres: Tyre[] | null }) {
  return (
    <section>
      <h2 className="h2">Pneus en direct</h2>
      <WheelGrid pressures={[0, 1, 2, 3].map((i) => tyres?.[i]?.pressure ?? null)}>
        {(i) => {
          const tyre = tyres?.[i]
          if (!tyre) return '–'
          return (
            <>
              {inUnit('temp', tyre.inner)} / {inUnit('temp', tyre.middle)} / {inUnit('temp', tyre.outer)}
              <br />
              cœur {inUnit('temp', tyre.core)}
            </>
          )
        }}
      </WheelGrid>
      <p className="hint text-center text-sm">Températures en {unit('temp')} : intérieur / milieu / extérieur.</p>
    </section>
  )
}
