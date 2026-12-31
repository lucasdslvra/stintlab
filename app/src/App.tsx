import { useState } from 'react'
import { useSnapshot, useTrackMap } from './api'
import { useDoneBeep } from './beep'
import { ContextBar } from './components/ContextBar'
import { Rail, TitleBar, type Screen } from './components/Header'
import { StatusBar } from './components/StatusBar'
import { UpdateButton } from './components/UpdateButton'
import { Analyse } from './screens/Analyse'
import { Compare } from './screens/Compare'
import { Drive } from './screens/Drive'
import { Games } from './screens/Games'
import { History } from './screens/History'
import { Preferences } from './screens/Preferences'
import { Setups } from './screens/Setups'
import { Strategy } from './screens/Strategy'
import { Tune } from './screens/Tune'
import { useSpeedTrace } from './trace'
import { useUpdates } from './update'

export function App() {
  // Demandé à chaque démarrage. La télémétrie, elle, est lue dès l'ouverture.
  const [chosen, setChosen] = useState(false)
  const [screen, setScreen] = useState<Screen>('drive')
  // Le stint analysé : celui en cours, ou un ancien ouvert depuis l'historique.
  const [stint, setStint] = useState<number | null>(null)
  // Essence de départ choisie dans Stratégie, à mettre dans le setup.
  const [litres, setLitres] = useState<number | null>(null)
  const snapshot = useSnapshot()
  const trace = useSpeedTrace(snapshot)
  const updates = useUpdates()
  const map = useTrackMap(snapshot?.map_version ?? 0)

  useDoneBeep(snapshot?.stint.state)

  const open = (id: number | null) => {
    setStint(id)
    setScreen('analyse')
  }

  // La démo n'enregistre rien : on peut la couper.
  const driving = snapshot?.connection === 'live' && !snapshot.demo

  if (!chosen) return snapshot && <Games snapshot={snapshot} onChoose={() => setChosen(true)} />
  return (
    <div className="flex h-full flex-col">
      <TitleBar session={snapshot?.session} onChangeGame={() => setChosen(false)} />
      <div className="flex min-h-0 flex-1">
        <Rail
          screen={screen}
          onNavigate={(next) => {
            setLitres(null)
            setScreen(next)
          }}
        />
        {snapshot && (
          <div className="flex min-w-0 flex-1 flex-col">
            <ContextBar snapshot={snapshot} onSetups={() => setScreen('setups')}>
              <UpdateButton updates={updates} driving={driving} />
            </ContextBar>
            {/* Chaque écran s'ouvre en haut. */}
            <div key={screen} className="flex flex-1 flex-col overflow-y-auto">
              {screen === 'drive' && (
                <Drive snapshot={snapshot} map={map} trace={trace} onAnalyse={() => open(null)} />
              )}
              {screen === 'analyse' && (
                <Analyse stint={stint} snapshot={snapshot} onCurrent={() => setStint(null)} onTune={() => setScreen('tune')} />
              )}
              {screen === 'tune' && (
                <Tune snapshot={snapshot} litres={litres} onDrive={() => setScreen('drive')} onStrategy={() => setScreen('strategy')} />
              )}
              {screen === 'strategy' && (
                <Strategy
                  snapshot={snapshot}
                  onFuel={(wanted) => {
                    setLitres(wanted)
                    setScreen('tune')
                  }}
                />
              )}
              {screen === 'compare' && (
                <Compare
                  snapshot={snapshot}
                  onDrive={() => setScreen('drive')}
                  onTune={() => setScreen('tune')}
                />
              )}
              {screen === 'setups' && <Setups snapshot={snapshot} onTune={() => setScreen('tune')} />}
              {screen === 'settings' && <Preferences updates={updates} driving={driving} onChangeGame={() => setChosen(false)} />}
              {screen === 'history' && <History onAnalyse={open} />}
            </div>
          </div>
        )}
      </div>
      {snapshot && <StatusBar snapshot={snapshot} />}
    </div>
  )
}
