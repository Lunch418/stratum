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

  useEffect(() => { fetch('/api/examples').then(r => r.json()).then(setExamples).catch(() => setError('Примеры не загрузились: ядро не отвечает')); }, []);

  async function start(url: string, run: boolean) {
    if (unsaved && !window.confirm('Есть несохранённые правки, они пропадут. Продолжить?')) return;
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
    } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    finally { setBusy(false); }
  }

  return (
    <div className="modal-backdrop" onMouseDown={onClose}>
      <div className="modal welcome" role="dialog" aria-label="Начало работы" onMouseDown={e => e.stopPropagation()}>
        <div className="panel-title">Начало работы <span className="spacer" /><button aria-label="Закрыть" title="Закрыть (Esc)" className="small ghost icon-only" onClick={onClose}><Icon name="close" /></button></div>
        <div className="modal-body">
          <div className="welcome-actions">
            <button autoFocus className="primary" disabled={busy} onClick={() => start('/api/starter', false)}><Icon name="plus" size={14} />Новый проект</button>
            <button disabled={busy} onClick={onOpen}><Icon name="open" size={14} />Открыть проект...</button>
          </div>
          <h3>Примеры</h3>
          <div className="welcome-examples">
            {examples.map(e => (
              <button key={e.id} className="welcome-example" disabled={busy}
                onClick={() => start('/api/example?id=' + encodeURIComponent(e.id), true)}>
                <b>{e.title}</b>
                <span className="muted small">{e.description}</span>
              </button>
            ))}
          </div>
          {error && <div className="welcome-error small" role="alert">{error}</div>}
        </div>
      </div>
    </div>
  );
}
