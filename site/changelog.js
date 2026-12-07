import { notepadToc } from './notepad.js';

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const inline = (s) =>
  esc(s)
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
    .replace(/\*([^*]+)\*/g, '<i>$1</i>')
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2">$1</a>');

// Just the Markdown CHANGELOG.md uses: ## versions, ### groups, - lists and paragraphs.
function render(md) {
  let html = '';
  let list = false;
  let first = true;
  for (const line of md.split(/\r?\n/)) {
    if (list && !line.startsWith('- ')) {
      html += '</ul>';
      list = false;
    }
    if (!line.trim() || line.startsWith('# ')) {
      continue;
    }
    if (line.startsWith('## ')) {
      const [name, date] = line.slice(3).split(' · ');
      const id = name.toLowerCase().replace(/[^a-z0-9]+/g, '-');
      html += `<h3 id="${id}" data-toc="${esc(name)}">${esc(name)}${first ? '<em>Latest</em>' : ''}<time>${esc(date ?? '')}</time></h3>`;
      first = false;
    } else if (line.startsWith('### ')) {
      html += `<h4 class="${esc(line.slice(4).toLowerCase())}">${esc(line.slice(4))}</h4>`;
    } else if (line.startsWith('- ')) {
      html += `${list ? '' : '<ul>'}<li>${inline(line.slice(2))}</li>`;
      list = true;
    } else {
      html += `<p>${inline(line)}</p>`;
    }
  }
  return html + (list ? '</ul>' : '');
}

const doc = document.getElementById('doc');
const res = await fetch('CHANGELOG.md', { cache: 'no-cache' });
if (!res.ok) {
  doc.innerHTML = `<p class="tip">Couldn't load the changelog (${res.status}). See the <a href="https://github.com/HappyRave/Heimdall/releases">releases</a> instead.</p>`;
  throw new Error(`CHANGELOG.md: HTTP ${res.status}`);
}
doc.innerHTML = render(await res.text());
notepadToc(doc, document.getElementById('toc'), document.getElementById('npPos'));
if (location.hash) {
  document.getElementById(location.hash.slice(1))?.scrollIntoView();
}
