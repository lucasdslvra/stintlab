import type { Snapshot } from './api'

export interface Step {
  text: string
  state: 'done' | 'now' | 'next'
}

/** Quoi faire à cette sortie, dans l'ordre. */
export function testPlan({ stint, setup, session, live }: Snapshot): Step[] {
  const { laps, warm_up, valid, target, state } = stint
  const first = laps[0]?.status
  // Sans sortie des stands, les pneus sont déjà chauds.
  const warming = warm_up > 0 && session?.kind !== 'race' && (first === undefined || first === 'out_lap')
  const warm = laps.filter((l) => l.status === 'out_lap' || l.status === 'warm_up').length
  const moving = laps.length > 0 || (live !== null && !live.in_pit)
  const steps: [text: string, done: boolean][] = []
  if (setup) steps.push([`Charge « ${setup} » dans le jeu`, moving])
  if (warming)
    steps.push([
      warm_up > 1 ? `Chauffe les pneus pendant ${warm_up} tours, sortie des stands comprise` : 'Chauffe les pneus pendant le tour de sortie',
      warm >= warm_up || valid > 0,
    ])
  steps.push([`Roule ${target} tours réguliers`, valid >= target || state === 'done'])
  steps.push(['Rentre aux stands et analyse tes tours', false])
  const now = steps.findIndex(([, done]) => !done)
  return steps.map(([text, done], i) => ({ text, state: done ? 'done' : i === now ? 'now' : 'next' }))
}
