// Экран приветствия: новый проект, открыть свой, наши примеры.
// Показывается при запуске без проекта и из меню "Начало и примеры".
import { useEffect, useState } from 'react';
import { api } from '../api';
import { useStore } from '../store';
import { unlockAudio } from '../audio';
import { Icon } from './Icon';

interface Example { id: string; title: string; description: string }

export function Welcome({ onClose, onOpen }: { onClose: () => void; onOpen: () => void }) {
  const openProject = useStore(s => s.openProject);
  const unsaved = useStore(s => s.unsaved);
  const [examples, setExamples] = useState<Example[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => { fetch('/api/examples').then(r => r.json()).then(setExamples).catch(() => setError('Не удалось получить список примеров')); }, []);

  async function start(url: string, run: boolean) {
    if (unsaved && !window.confirm('В текущем проекте есть несохранённые правки - они пропадут. Продолжить?')) return;
    setBusy(true);
    setError('');
    try {
      if (run) unlockAudio();
      const r = await fetch(url, { method: 'POST' });
      const j = await r.json();
      if (!r.ok) throw new Error(j.error ?? r.statusText);
      await openProject(j.dir);
      useStore.getState().setTab(run ? 'model' : 'scheme');
      if (run) await api.event('type=run');
      onClose();
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }

  return (
    <div className="modal-backdrop" onMouseDown={onClose}>
      <div className="modal welcome" style={{ width: 'min(620px, 94vw)' }} role="dialog" aria-label="Начало работы" onMouseDown={e => e.stopPropagation()}>
        <div className="panel-title">Начало работы <span className="spacer" /><button aria-label="Закрыть" title="Закрыть (Esc)" className="small ghost icon-only" onClick={onClose}><Icon name="close" /></button></div>
        <div className="modal-body" style={{ maxHeight: '70vh', overflow: 'auto' }}>
          <div className="welcome-actions" style={{ display: 'flex', gap: 8 }}>
            <button autoFocus className="primary" disabled={busy} onClick={() => start('/api/starter', false)}>Новый проект</button>
            <button disabled={busy} onClick={onOpen}>Открыть проект...</button>
          </div>
          <div className="panel-title" style={{ padding: '12px 0 4px', border: 0 }}>Примеры</div>
          <div className="welcome-examples" style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(240px, 1fr))', gap: 8 }}>
            {examples.map(e => (
              <button key={e.id} className="welcome-example" disabled={busy} style={{ display: 'block', textAlign: 'left', height: 'auto', padding: 8, whiteSpace: 'normal' }}
                onClick={() => start('/api/example?id=' + encodeURIComponent(e.id), true)}>
                <b style={{ display: 'block' }}>{e.title}</b>
                <span className="muted small">{e.description}</span>
              </button>
            ))}
          </div>
          {error && <div className="small" role="alert" style={{ marginTop: 8 }}>{error}</div>}
        </div>
      </div>
    </div>
  );
}
