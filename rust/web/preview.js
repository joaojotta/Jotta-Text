// Preview resources stay in the parent app. Page scripts run in an opaque iframe.
const ORIGIN = 'https://jotta-preview.invalid';
const MAX_FILE = 16 * 1024 * 1024;
const MAX_TOTAL = 64 * 1024 * 1024;
const assets = new Map();
let database;
let storageIssue = '';
let state;
let generation = 0;
let onClose = () => {};
let projectRecord;
let pendingProject;
const $ = id => document.getElementById(id);
const mime = {html:'text/html',htm:'text/html',xhtml:'text/html',css:'text/css',js:'text/javascript',mjs:'text/javascript',cjs:'text/javascript',json:'application/json',svg:'image/svg+xml',png:'image/png',jpg:'image/jpeg',jpeg:'image/jpeg',gif:'image/gif',webp:'image/webp',ico:'image/x-icon',woff:'font/woff',woff2:'font/woff2',ttf:'font/ttf',otf:'font/otf',txt:'text/plain'};
const extension = name => name.split('.').at(-1).toLowerCase();
function key(name) {
  const parts = name.replaceAll('\\', '/').split('/');
  if (!name || parts.some(part => !part || part === '.' || part === '..' || part.includes('\0'))) throw new Error('Invalid preview resource path');
  return parts.join('/');
}
function location(value, base) {
  const url = new URL(value, ORIGIN + '/' + base.split('/').map(encodeURIComponent).join('/'));
  if (url.origin !== ORIGIN) return null;
  return {path: key(decodeURIComponent(url.pathname.slice(1))), hash: url.hash};
}
function data(bytes, type) {
  let binary = '';
  for (let index = 0; index < bytes.length; index += 8192) binary += String.fromCharCode(...bytes.subarray(index, index + 8192));
  return 'data:' + type + ';base64,' + btoa(binary);
}
const encoded = (text, type) => data(new TextEncoder().encode(text), type);
const text = bytes => new TextDecoder('utf-8', {ignoreBOM:true}).decode(bytes);
const ready = new Promise(resolve => {
  try {
    const request = indexedDB.open('jotta-text-preview-v1', 2);
    request.onupgradeneeded = () => {
      for (const name of ['files', 'meta']) if (!request.result.objectStoreNames.contains(name)) request.result.createObjectStore(name);
    };
    request.onerror = () => { storageIssue = 'Preview assets will need to be imported again after reload.'; resolve(); };
    request.onsuccess = () => {
      database = request.result;
      database.onversionchange = () => { database.close(); database = null; };
      const transaction = database.transaction(['files', 'meta']);
      const store = transaction.objectStore('files');
      let loadedFiles = false, loadedProject = false;
      const finish = () => { if (loadedFiles && loadedProject) resolve(); };
      const metadata = transaction.objectStore('meta').get('project');
      metadata.onsuccess = () => { projectRecord = metadata.result; loadedProject = true; finish(); };
      metadata.onerror = () => { loadedProject = true; finish(); };
      const loading = store.openCursor(); let total = 0;
      loading.onerror = () => { loadedFiles = true; finish(); };
      loading.onsuccess = () => {
        const cursor = loading.result;
        if (!cursor) { loadedFiles = true; finish(); return; }
        try {
          const name = key(String(cursor.key)); const bytes = new Uint8Array(cursor.value);
          if (bytes.length <= MAX_FILE && total + bytes.length <= MAX_TOTAL && assets.size < 10000) { assets.set(name, bytes); total += bytes.length; }
        } catch { /* Skip malformed cache entries; editor recovery is separate. */ }
        cursor.continue();
      };
    };
  } catch { storageIssue = 'Preview assets will need to be imported again after reload.'; resolve(); }
});
async function persist(entries, project) {
  if (!database) return;
  await new Promise(resolve => {
    try {
      const transaction = database.transaction(['files', 'meta'], 'readwrite');
      for (const [name, bytes] of entries) transaction.objectStore('files').put(bytes, name);
      if (project) transaction.objectStore('meta').put(project, 'project');
      transaction.oncomplete = resolve;
      transaction.onabort = transaction.onerror = () => { storageIssue = 'Preview assets could not be kept after reload; the current preview still works.'; resolve(); };
    } catch { storageIssue = 'Preview assets could not be kept after reload; the current preview still works.'; resolve(); }
  });
}
export async function file_key(name) {
  await ready;
  name = key(name);
  if (!name.includes('/')) {
    const matches = (projectRecord?.paths || []).filter(path => path.split('/').at(-1) === name);
    if (matches.length === 1) return matches[0];
    if (projectRecord?.paths?.some(path => path.startsWith(projectRecord.name + '/'))) return key(projectRecord.name + '/' + name);
  }
  return name;
}
export async function remember_file(name, bytes) {
  name = await file_key(name);
  const total = [...assets.values()].reduce((sum, value) => sum + value.length, 0) - (assets.get(name)?.length || 0) + bytes.length;
  if (bytes.length <= MAX_FILE && total <= MAX_TOTAL && (assets.has(name) || assets.size < 10000)) {
    assets.set(name, bytes); await persist([[name, bytes]]);
  }
  return name;
}
function tree(record) {
  if (!record || typeof record.name !== 'string' || !Array.isArray(record.paths)) return null;
  const nodes = new Map();
  for (const item of record.paths.slice(0, 10000)) {
    let path; try { path = key(item); } catch { continue; }
    if (!assets.has(path)) continue;
    const parts = path.split('/'); if (parts.length > 32) continue;
    const first = parts[0] === record.name ? 1 : 0;
    let children = nodes;
    for (let index = first; index < parts.length; index++) {
      const name = parts[index]; const part = parts.slice(0, index + 1).join('/');
      if (!children.has(name)) children.set(name, {name, key:part, children:new Map(), directory:index < parts.length - 1});
      const node = children.get(name); children = node.children;
    }
  }
  const entries = [];
  function walk(nodes, depth) {
    for (const node of [...nodes.values()].sort((left, right) => Number(right.directory) - Number(left.directory) || left.name.localeCompare(right.name))) {
      entries.push({name:node.name, key:node.key, depth, directory:node.directory});
      if (node.directory) walk(node.children, depth + 1);
    }
  }
  walk(nodes, 0); return {name:record.name, key:'browser:' + record.name, entries};
}
export function take_project() { const project = pendingProject; pendingProject = null; return project ? JSON.stringify(project) : ''; }
export async function restore_project() { await ready; return JSON.stringify(tree(projectRecord)); }
export async function read_file(path) {
  await ready; path = key(path);
  const bytes = assets.get(path);
  if (!bytes) throw new Error('Re-import the site folder to open this file.');
  if (bytes.length > 2 * 1024 * 1024) throw new Error('Jotta Text currently supports text files up to 2 MiB.');
  if (bytes.includes(0)) throw new Error('This asset can be previewed, but the editor only opens UTF-8 text files.');
  const source = new TextDecoder('utf-8', {fatal:true, ignoreBOM:true}).decode(bytes);
  return JSON.stringify({name:path.split('/').at(-1), key:path, text:source});
}
export async function choose_folder() {
  const selected = await new Promise(resolve => {
    const dialog = document.createElement('dialog'); dialog.className = 'jotta-dialog';
    const heading = document.createElement('h2'); heading.textContent = 'Open site folder';
    const input = document.createElement('input'); input.type = 'file'; input.multiple = true; input.webkitdirectory = true;
    const cancel = document.createElement('button'); cancel.textContent = 'Cancel';
    const finish = files => { dialog.remove(); document.getElementById('editor')?.focus(); resolve(files); };
    input.addEventListener('change', () => finish([...input.files]), {once:true});
    input.addEventListener('cancel', () => finish(null), {once:true});
    cancel.onclick = () => finish(null); dialog.oncancel = event => { event.preventDefault(); finish(null); };
    dialog.append(heading, input, cancel); document.body.append(dialog); dialog.showModal(); input.click();
  });
  return JSON.stringify(selected ? await import_folder(selected, false) : null);
}
async function import_folder(selected, notify) {
  await ready;
  if (selected.length > 10000 || selected.some(file => file.size > MAX_FILE) || selected.reduce((sum, file) => sum + file.size, 0) > MAX_TOTAL)
    throw new Error('Choose a site with at most 10,000 files, 16 MiB per file and 64 MiB total.');
  const entries = [];
  for (const file of selected) {
    const relative = file.webkitRelativePath || file.name;
    entries.push([key(relative), new Uint8Array(await file.arrayBuffer())]);
  }
  const total = new Map(assets); for (const [name, bytes] of entries) total.set(name, bytes);
  if ([...total.values()].reduce((sum, bytes) => sum + bytes.length, 0) > MAX_TOTAL || total.size > 10000) throw new Error('The preview asset cache is full. Import a smaller site.');
  for (const [name, bytes] of entries) assets.set(name, bytes);
  projectRecord = {name:selected[0]?.webkitRelativePath?.split('/')[0] || 'Site', paths:entries.map(([name]) => name)};
  await persist(entries, projectRecord);
  const project = tree(projectRecord); if (notify) pendingProject = project;
  await render(); return project;
}
function resources() {
  const files = new Map(assets);
  for (const [name, source] of Object.entries(state?.files || {})) {
    try { files.set(key(name), new TextEncoder().encode(source)); } catch { /* Invalid imported identities cannot escape the virtual project. */ }
  }
  return files;
}
function lookup(files, path) {
  if (files.has(path)) return path;
  const rooted = projectRecord?.name + '/' + path;
  if (files.has(rooted)) return rooted;
  const matches = [...files.keys()].filter(name => name.split('/').at(-1) === path.split('/').at(-1));
  return matches.length === 1 ? matches[0] : null;
}
function build(files, entry) {
  const missing = new Set();
  function resource(value, base, chain = []) {
    if (!value || /^(?:[a-z][a-z\d+.-]*:|\/\/|#)/i.test(value)) return value;
    let target;
    try { target = location(value, base); } catch { return 'data:,'; }
    if (!target) return value;
    if (extension(target.path) === 'php') { missing.add('PHP needs a desktop PHP server'); return 'data:,'; }
    const path = lookup(files, target.path);
    if (!path) { missing.add(target.path); return 'data:,'; }
    const type = mime[extension(path)] || 'application/octet-stream';
    if (type === 'text/css') {
      if (chain.includes(path) || chain.length >= 16) return 'data:text/css,';
      return encoded(css(text(files.get(path)), path, [...chain, path]), type);
    }
    return data(files.get(path), type) + target.hash;
  }
  function css(source, base, chain = []) {
    source = source.replace(/@import\s+(["'])([^"']+)\1/g, (match, quote, value) => `@import url("${resource(value, base, chain)}")`);
    return source.replace(/url\(\s*(["']?)([^"')]+)\1\s*\)/g, (match, quote, value) => `url("${resource(value.trim(), base, chain)}")`);
  }
  const source = lookup(files, entry);
  if (!source || extension(entry) === 'php') return {html:'<!doctype html><p>This page is not available. Open an HTML file or import its site folder.</p>', missing};
  entry = source;
  const doc = new DOMParser().parseFromString(text(files.get(source)), 'text/html');
  doc.querySelectorAll('base').forEach(element => element.remove());
  for (const element of doc.querySelectorAll('[src],link[href],video[poster],object[data]')) {
    const attribute = element.hasAttribute('src') ? 'src' : element.hasAttribute('poster') ? 'poster' : element.hasAttribute('data') ? 'data' : 'href';
    element.setAttribute(attribute, resource(element.getAttribute(attribute), entry));
  }
  for (const element of doc.querySelectorAll('style')) element.textContent = css(element.textContent, entry).replaceAll('</style', '<\\/style');
  for (const element of doc.querySelectorAll('[style]')) element.setAttribute('style', css(element.getAttribute('style'), entry));
  for (const element of doc.querySelectorAll('[srcset]')) {
    if (!element.getAttribute('srcset').includes('data:')) element.setAttribute('srcset', element.getAttribute('srcset').split(',').map(part => {
      const [url, ...descriptor] = part.trim().split(/\s+/); return [resource(url, entry), ...descriptor].join(' ');
    }).join(', '));
  }
  for (const element of doc.querySelectorAll('a[href],area[href]')) {
    const value = element.getAttribute('href');
    if (!value || /^(?:[a-z][a-z\d+.-]*:|\/\/|#)/i.test(value)) continue;
    try { const target = location(value, entry); if (target) { element.dataset.jottaPreviewPath = ORIGIN + '/' + target.path.split('/').map(encodeURIComponent).join('/') + target.hash; element.setAttribute('href', '#'); } } catch { /* Leave invalid links inert. */ }
  }
  const bridge = doc.createElement('script');
  const base = JSON.stringify(ORIGIN + '/' + entry.split('/').map(encodeURIComponent).join('/')).replaceAll('<', '\\u003c');
  bridge.textContent = `(()=>{
    const base=${base}, token=${generation};
    addEventListener('click', event=>{const link=event.target.closest?.('[data-jotta-preview-path]');if(link){event.preventDefault();parent.postMessage({jottaPreview:token,navigate:link.dataset.jottaPreviewPath},'*');}});
    const original=fetch;
    globalThis.fetch=(input,init)=>{
      const value=typeof input==='string'||input instanceof URL?String(input):input.url;
      const url=new URL(value,base);
      if(url.origin!==new URL(base).origin)return original(input,init);
      const method=(init?.method||input?.method||'GET').toUpperCase();
      if(!['GET','HEAD'].includes(method))return Promise.resolve(new Response('Static preview only supports GET/HEAD',{status:405}));
      return new Promise((resolve,reject)=>{const channel=new MessageChannel();const timer=setTimeout(()=>{channel.port1.close();reject(new Error('Preview resource request timed out'));},5000);channel.port1.onmessage=event=>{clearTimeout(timer);channel.port1.close();resolve(new Response(method==='HEAD'?null:event.data.bytes,{status:event.data.status,headers:{'Content-Type':event.data.type}}));};parent.postMessage({jottaPreview:token,resource:url.pathname},'*',[channel.port2]);});
    };
  })();`;
  doc.head.prepend(bridge);
  return {html:'<!doctype html>' + doc.documentElement.outerHTML, missing};
}
async function render() {
  const version = ++generation;
  await ready;
  if (!state || $('preview-panel').hidden || version !== generation) return;
  try {
    const result = build(resources(), state.entry);
    $('preview-address').textContent = state.entry;
    $('preview-frame').srcdoc = result.html;
    $('preview-status').textContent = result.missing.size ? 'Missing resources — import the site folder: ' + [...result.missing].join(', ') : storageIssue || 'Live preview';
    $('preview-status').title = $('preview-status').textContent;
  } catch (error) { $('preview-status').textContent = 'Could not render preview: ' + (error.message || error); }
}
function resize() { window.dispatchEvent(new Event('resize')); }
export function start(payload, closed) { state = {...payload, sourceEntry:payload.entry}; onClose = closed; $('preview-panel').hidden = false; resize(); return render(); }
export function update(payload) { if (state) { if (state.entry === state.sourceEntry) state.entry = payload.entry; state.sourceEntry = payload.entry; state.files = payload.files; return render(); } }
export function close() { state = null; generation++; $('preview-panel').hidden = true; $('preview-frame').srcdoc = ''; resize(); }
$('close-preview').addEventListener('click', () => { close(); onClose(); });
$('reload-preview').addEventListener('click', () => { void render(); });
$('preview-assets').addEventListener('change', async event => {
  const selected = [...event.target.files]; event.target.value = '';
  try {
    await import_folder(selected, true);
    document.querySelector('input[data-jotta-editor]')?.focus();
  } catch (error) { $('preview-status').textContent = 'Could not import preview assets: ' + (error.message || error); }
});
window.addEventListener('message', event => {
  if (!state || event.source !== $('preview-frame').contentWindow || event.data?.jottaPreview !== generation) return;
  if (typeof event.data.navigate === 'string') {
    try {
      const url = location(event.data.navigate, state.entry);
      if (url && mime[extension(url.path)] === 'text/html') { state.entry = url.path; void render(); }
    } catch { /* Navigation is restricted to imported project pages. */ }
  }
  if (typeof event.data.resource === 'string' && event.ports[0]) {
    let name;
    try { name = key(decodeURIComponent(event.data.resource.replace(/^\//, ''))); } catch { name = ''; }
    const files = resources(); const path = lookup(files, name);
    const bytes = path && extension(path) !== 'php' ? files.get(path).slice() : new TextEncoder().encode('Preview resource not found');
    event.ports[0].postMessage({bytes, status:path && extension(path) !== 'php' ? 200 : 404, type:path ? mime[extension(path)] || 'application/octet-stream' : 'text/plain'}, [bytes.buffer]);
    event.ports[0].close();
  }
});
const grip = $('preview-resize');
grip.addEventListener('pointerdown', event => { grip.setPointerCapture(event.pointerId); event.preventDefault(); });
grip.addEventListener('pointermove', event => {
  if (!grip.hasPointerCapture(event.pointerId)) return;
  $('preview-panel').style.width = Math.max(280, Math.min(innerWidth * 0.75, innerWidth - event.clientX)) + 'px'; resize();
});
