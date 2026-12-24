import { useState } from 'react'
import { useSnapshot, useTrackMap } from './api'
import { useDoneBeep } from './beep'
import { ContextBar } from './components/ContextBar'
import { Header, type Screen } from './components/Header'
import { UpdateButton } from './components/UpdateButton'
import { Analyse } from './screens/Analyse'
import { Compare } from './screens/Compare'
import { Drive } from './screens/Drive'
import { Games } from './screens/Games'
import { History } from './screens/History'
import { Preferences } from './screens/Preferences'
import { Setups } from './screens/Setups'
import { Tune } from './screens/Tune'
import { useUpdates } from './update'

export function App() {
  // Demandé à chaque démarrage. La télémétrie, elle, est lue dès l'ouverture.
  const [chosen, setChosen] = useState(false)
  const [screen, setScreen] = useState<Screen>('drive')
  // Le stint analysé : celui en cours, ou un ancien ouvert depuis l'historique.
  const [stint, setStint] = useState<number | null>(null)
  const snapshot = useSnapshot()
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
      <Header screen={screen} onNavigate={setScreen} onChangeGame={() => setChosen(false)} />
      {snapshot && (
        <>
          <ContextBar snapshot={snapshot} onSetups={() => setScreen('setups')}>
            <UpdateButton updates={updates} driving={driving} />
          </ContextBar>
          <div className="flex-1 overflow-y-auto">
            {screen === 'drive' && (
              <Drive snapshot={snapshot} map={map} onAnalyse={() => open(null)} />
            )}
            {screen === 'analyse' && (
              <Analyse stint={stint} snapshot={snapshot} onCurrent={() => setStint(null)} onTune={() => setScreen('tune')} />
            )}
            {screen === 'tune' && <Tune snapshot={snapshot} onDrive={() => setScreen('drive')} />}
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
        </>
      )}
    </div>
  )
}
