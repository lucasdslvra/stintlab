import { useState } from 'react'
import { useSnapshot, useTrackMap } from './api'
import { ContextBar } from './components/ContextBar'
import { Header, type Screen } from './components/Header'
import { Analyse } from './screens/Analyse'
import { Drive } from './screens/Drive'
import { History } from './screens/History'

export function App() {
  const [screen, setScreen] = useState<Screen>('drive')
  // Le stint analysé : celui en cours, ou un ancien ouvert depuis l'historique.
  const [stint, setStint] = useState<number | null>(null)
  const snapshot = useSnapshot()
  const map = useTrackMap(snapshot?.map_version ?? 0)

  const open = (id: number | null) => {
    setStint(id)
    setScreen('analyse')
  }

  return (
    <div className="flex h-full flex-col">
      <Header screen={screen} onNavigate={setScreen} />
      {snapshot && (
        <>
          <ContextBar snapshot={snapshot} />
          <div className="flex-1 overflow-y-auto">
            {screen === 'drive' && (
              <Drive snapshot={snapshot} map={map} onAnalyse={() => open(null)} />
            )}
            {screen === 'analyse' && (
              <Analyse stint={stint} snapshot={snapshot} onCurrent={() => setStint(null)} />
            )}
            {screen === 'history' && <History onAnalyse={open} />}
          </div>
        </>
      )}
    </div>
  )
}
