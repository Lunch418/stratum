// Справка: наши темы (src/help/*.md) и справочник функций (lang-data.json)
// вшиты в приложение. F1 в редакторе открывает слово под курсором. Если у
// пользователя локально собрана справка Stratum 2000, функция получает на неё
// ссылку - это необязательное дополнение.
import { useEffect, useState } from 'react';
import { useStore } from '../store';
import langData from '../lang-data.json';
import { Icon } from './Icon';
import './help.css';

interface Func { name: string; sig: string; desc: string; group: string; example?: string }
const functions = langData.functions as Func[];
const byName = new Map(functions.map(f => [f.name.toLowerCase(), f]));

const sources = import.meta.glob('../help/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const articles = Object.keys(sources).sort().map(path => {
  const text = sources[path];
  return { id: path.replace(/^.*\/\d+-|\.md$/g, ''), title: text.split('\n')[0].replace(/^#\s*/, ''), text };
});

const keywords: Record<string, string> = {
  if: 'control', else: 'control', endif: 'control', switch: 'control', case: 'control', default: 'control', endswitch: 'control',
  while: 'control', endwhile: 'control', do: 'control', until: 'control', break: 'control',
  function: 'links', return: 'links', parameter: 'types', local: 'types', nosave: 'types',
  float: 'types', string: 'types', handle: 'types', colorref: 'types', msg: 'messages', xpos: 'messages', ypos: 'messages',
};

const GROUPS = '@functions';
const GROUP = '@group:';
const ORIGINAL = '@original:';

function escapeHtml(s: string) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

const link = (topic: string, text: string) => `<a href="#" data-topic="${escapeHtml(topic)}">${text}</a>`;

// достаточное подмножество markdown: заголовки, ссылки, блоки кода, списки, абзацы
function render(md: string): string {
  const out: string[] = [];
  let para: string[] = [];
  let list: string[] = [];
  let code: string[] | null = null;
  const inline = (t: string) => escapeHtml(t)
    .replace(/\[([^\]]+)\]\(([^)]+)\.md\)/g, (_m, text, topic) => link(topic, text))
    .replace(/`([^`]+)`/g, (_m, c: string) => byName.has(c.toLowerCase()) ? link(c, `<code>${c}</code>`) : `<code>${c}</code>`)
    .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>');
  const flush = () => {
    if (para.length) out.push(`<p>${inline(para.join(' '))}</p>`);
    if (list.length) out.push(`<ul>${list.map(i => `<li>${inline(i)}</li>`).join('')}</ul>`);
    para = []; list = [];
  };
  for (const raw of md.split('\n')) {
    const line = raw.replace(/\s+$/, '');
    if (line.startsWith('```')) {
      if (code) { out.push(`<pre><code>${escapeHtml(code.join('\n'))}</code></pre>`); code = null; } else { flush(); code = []; }
      continue;
    }
    if (code) { code.push(line); continue; }
    const h = line.match(/^(#{1,4})\s+(.*)/);
    const item = line.match(/^\s*(?:-|\*|\d+\.)\s+(.*)/);
    if (h) { flush(); out.push(`<h${h[1].length + 1}>${inline(h[2])}</h${h[1].length + 1}>`); }
    else if (item) { if (para.length) flush(); list.push(item[1]); }
    else if (!line) flush();
    else if (list.length && /^\s/.test(line)) list[list.length - 1] += ' ' + line.trim();
    else { if (list.length) flush(); para.push(line); }
  }
  flush();
  return out.join('\n');
}

function groups(): string[] {
  return [...new Set(functions.map(f => f.group))].sort((a, b) => a.localeCompare(b, 'ru'));
}

// страница по имени темы: статья, функция, список; null - ничего своего нет
function page(topic: string): string | null {
  const low = topic.toLowerCase();
  const f = byName.get(low);
  const article = articles.find(a => a.id === low || a.title.toLowerCase() === low) ?? (f ? undefined : articles.find(a => a.id === keywords[low]));
  if (article) return render(article.text);
  if (f) {
    return render(`# ${f.name}\n\n\`\`\`\n${f.sig}\n\`\`\`\n\n${f.desc}\n${f.example ? `\n## Пример\n\n\`\`\`\n${f.example}\n\`\`\`\n` : ''}`)
      + `<p>${link(GROUP + f.group, 'Раздел: ' + escapeHtml(f.group))}</p>`;
  }
  if (topic === GROUPS) return `<h2>Справочник функций</h2><ul>${groups().map(g => `<li>${link(GROUP + g, escapeHtml(g))}</li>`).join('')}</ul>`;
  if (topic.startsWith(GROUP)) {
    const g = topic.slice(GROUP.length);
    return `<h2>${escapeHtml(g)}</h2><ul>${functions.filter(x => x.group === g).map(x => `<li>${link(x.name, x.name)} - ${escapeHtml(x.desc)}</li>`).join('')}</ul>`;
  }
  return null;
}

const contents = `<h2>Содержание</h2><ul>${articles.map(a => `<li>${link(a.id, escapeHtml(a.title))}</li>`).join('')}<li>${link(GROUPS, 'Справочник функций')}</li></ul>
<p>F1 в редакторе открывает слово под курсором.</p>`;

function search(query: string): { topic: string; title: string }[] {
  const q = query.toLowerCase();
  const names = functions.filter(f => f.name.toLowerCase().includes(q))
    .sort((a, b) => Number(!a.name.toLowerCase().startsWith(q)) - Number(!b.name.toLowerCase().startsWith(q)) || a.name.length - b.name.length);
  const texts = articles.filter(a => a.text.toLowerCase().includes(q))
    .sort((a, b) => Number(!a.title.toLowerCase().includes(q)) - Number(!b.title.toLowerCase().includes(q)));
  const described = functions.filter(f => !names.includes(f) && f.desc.toLowerCase().includes(q));
  // точное имя функции - первым, иначе его заслоняют статьи, где она упомянута
  const exact = byName.get(q);
  const hit = (f: Func) => ({ topic: f.name, title: f.name });
  return [
    ...(exact ? [hit(exact)] : []),
    ...texts.map(a => ({ topic: a.id, title: a.title })),
    ...[...names, ...described].filter(f => f !== exact).map(hit),
  ].slice(0, 50);
}

export function Help() {
  const topic = useStore(s => s.helpTopic);
  const setHelpTopic = useStore(s => s.setHelpTopic);
  const [query, setQuery] = useState('');
  const [original, setOriginal] = useState<{ topic: string; html: string } | null>(null);

  const hits = query.trim().length < 2 ? [] : search(query.trim());
  const wanted = topic?.startsWith(ORIGINAL) ? topic.slice(ORIGINAL.length) : topic;

  useEffect(() => {
    if (!wanted || !byName.has(wanted.toLowerCase())) return;
    let alive = true;
    fetch(`/api/help/${encodeURIComponent(wanted)}`).then(async r => {
      if (!r.ok) return;
      const j = await r.json();
      // картинки оригинала не подгружаются: остаётся только текст
      if (alive) setOriginal({ topic: wanted.toLowerCase(), html: render(String(j.markdown).replace(/!\[[^\]]*\]\([^)]*\)/g, '')) });
    }).catch(() => {});
    return () => { alive = false; };
  }, [wanted]);

  const local = original && wanted && original.topic === wanted.toLowerCase() ? original.html : null;
  let html = contents;
  if (topic) {
    if (topic.startsWith(ORIGINAL)) html = local ?? contents;
    else {
      const own = page(topic);
      const found = own === null ? search(topic) : [];
      html = own !== null
        ? own + (local ? `<p>${link(ORIGINAL + topic, 'Локальная справка Stratum 2000')}</p>` : '')
        : `<p>Нет темы "${escapeHtml(topic)}".</p><ul>${found.map(h => `<li>${link(h.topic, escapeHtml(h.title))}</li>`).join('')}</ul>${contents}`;
    }
  }

  return (
    <>
      <div className="panel-title">Справка <span className="spacer" />{topic && <button aria-label="К содержанию" title="К содержанию" className="small ghost icon-only" onClick={() => setHelpTopic(null)}><Icon name="close" /></button>}</div>
      <div className="filter"><input type="search" placeholder="Функция или тема (F1 в коде)" value={query} onChange={e => setQuery(e.target.value)} /></div>
      {hits.length > 0 && (
        <div className="tree" style={{ maxHeight: 160, overflow: 'auto', borderBottom: '1px solid var(--border)' }}>
          {hits.map(h => <div key={h.topic} className="tree-row" onClick={() => { setHelpTopic(h.topic); setQuery(''); }}>{h.title}</div>)}
        </div>
      )}
      <div key={topic ?? ''} className="scroll help-body" onClick={e => {
        const a = (e.target as HTMLElement).closest('a[data-topic]') as HTMLElement | null;
        if (a) { e.preventDefault(); setHelpTopic(a.dataset.topic!); }
      }}>
        <div dangerouslySetInnerHTML={{ __html: html }} />
      </div>
    </>
  );
}
