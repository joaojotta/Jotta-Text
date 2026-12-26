// Browser IO adapter. Documents, editing, tabs and history remain in Rust.
const MAX_FILE_BYTES = 2 * 1024 * 1024;
const formatting = new Map();
export async function expand_emmet(payload) {
  const module = await import(new URL('./formatter/emmet.js', document.baseURI));
  return module.expand(JSON.parse(payload));
}
export function format_buffer(payload, token) {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./formatter/worker.js', document.baseURI), {type: 'module'});
    const finish = (error, result) => {
      clearTimeout(timer); worker.terminate(); formatting.delete(token);
      if (error) reject(String(error)); else resolve(result);
    };
    const timer = setTimeout(() => finish('Formatting timed out. Your document was left unchanged.'), 30000);
    formatting.set(token, () => finish('Formatting cancelled.'));
    worker.onmessage = event => {
      const {error, result} = event.data;
      finish(error || (typeof result !== 'string' || new TextEncoder().encode(result).length > 8 * 1024 * 1024 ? 'Invalid formatter response' : null), result);
    };
    worker.onerror = event => finish(event.message || 'Could not load the bundled formatter.');
    worker.postMessage(JSON.parse(payload));
  });
}
export function cancel_format(token) { formatting.get(token)?.(); }
function focus_editor() { document.querySelector('input[data-jotta-editor]')?.focus(); }
let previewModule;
let previewValue;
let previewOpen = false;
let previewGeneration = 0;
function preview_support() {
  return previewModule ||= import(new URL('./preview.js', document.baseURI)).then(module => (previewValue = module));
}
function preview_error(error) {
  document.getElementById('preview-status').textContent = 'Could not open Web Preview: ' + (error.message || error);
}
export function open_preview(payload) {
  previewOpen = true;
  const generation = ++previewGeneration;
  document.getElementById('preview-panel').hidden = false;
  window.dispatchEvent(new Event('resize'));
  void preview_support().then(module => {
    if (previewOpen && generation === previewGeneration) return module.start(JSON.parse(payload), () => { previewOpen = false; previewGeneration++; focus_editor(); });
  }).catch(preview_error);
}
export function update_preview(payload) {
  const generation = previewGeneration;
  if (previewOpen) void preview_support().then(module => {
    if (previewOpen && generation === previewGeneration) return module.update(JSON.parse(payload));
  }).catch(preview_error);
}
export function close_preview() {
  previewOpen = false; previewGeneration++;
  if (previewValue) previewValue.close();
}
export function preview_is_open() { return previewOpen; }
export async function pick_folder() { return (await preview_support()).choose_folder(); }
export async function restore_folder() { return (await preview_support()).restore_project(); }
export async function read_file(key) { return (await preview_support()).read_file(key); }
export function yield_task() { return new Promise(resolve => setTimeout(resolve, 0)); }
export function take_project() { return previewValue?.take_project() || ''; }

function dialog(title) {
  const element = document.createElement('dialog');
  element.className = 'jotta-dialog';
  const heading = document.createElement('h2');
  heading.textContent = title;
  element.append(heading);
  document.body.append(element);
  return element;
}

export async function pick_files() {
  const files = await new Promise(resolve => {
    const element = dialog('Open files');
    const input = document.createElement('input');
    input.type = 'file'; input.multiple = true;
    const cancel = document.createElement('button');
    cancel.textContent = 'Cancel';
    const finish = files => { element.remove(); focus_editor(); resolve(files); };
    input.addEventListener('change', () => finish(Array.from(input.files || [])), {once: true});
    input.addEventListener('cancel', () => finish([]), {once: true});
    cancel.addEventListener('click', () => finish([]));
    element.addEventListener('cancel', event => { event.preventDefault(); finish([]); });
    element.append(input, cancel);
    element.showModal(); input.click();
  });
  const loaded = [];
  for (const file of files) {
    if (file.size > MAX_FILE_BYTES) throw new Error('Jotta Text currently supports files up to 2 MiB.');
    const bytes = new Uint8Array(await file.arrayBuffer());
    if (bytes.includes(0)) throw new Error('Binary files are not supported in Jotta Text.');
    let text;
    try { text = new TextDecoder('utf-8', {fatal: true, ignoreBOM: true}).decode(bytes); }
    catch { throw new Error('This file is not valid UTF-8.'); }
    const key = await (await preview_support()).remember_file(file.name, bytes);
    loaded.push({name: file.name, key, text});
  }
  return JSON.stringify(loaded);
}

function download(name, text) {
  const url = URL.createObjectURL(new Blob([text], {type: 'text/plain;charset=utf-8'}));
  const link = document.createElement('a');
  link.href = url; link.download = name;
  document.body.append(link); link.click(); link.remove();
  focus_editor();
  // Give the browser time to consume the object URL.
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

export async function download_file(name, askName, text, otherKeys, originalKey) {
  const others = JSON.parse(otherKeys);
  if (!askName) {
    const module = await preview_support();
    const key = await module.file_key(originalKey || name);
    if (others.includes(key)) throw new Error('This file is already open in another tab.');
    await module.remember_file(key, new TextEncoder().encode(text));
    download(name, text); return key;
  }
  return new Promise(resolve => {
    const element = dialog('Save a copy');
    const form = document.createElement('form');
    const label = document.createElement('label');
    label.textContent = 'Filename ';
    const input = document.createElement('input');
    input.name = 'filename'; input.value = name; input.required = true;
    label.append(input);
    const error = document.createElement('p');
    error.setAttribute('role', 'alert');
    const save = document.createElement('button'); save.textContent = 'Download'; save.type = 'submit';
    const cancel = document.createElement('button'); cancel.textContent = 'Cancel'; cancel.type = 'button';
    const finish = name => { element.remove(); focus_editor(); resolve(name); };
    form.addEventListener('submit', async event => {
      event.preventDefault();
      const name = input.value.trim();
      if (!name || name === '.' || name === '..' || /[/\\\0]/.test(name)) { error.textContent = 'Choose a filename without path separators.'; return; }
      if (others.includes(name)) { error.textContent = 'This file is already open in another tab.'; return; }
      const module = await preview_support();
      const key = await module.file_key(name);
      if (others.includes(key)) { error.textContent = 'This file is already open in another tab.'; return; }
      await module.remember_file(key, new TextEncoder().encode(text));
      download(name, text); finish(key);
    });
    cancel.addEventListener('click', () => finish(null));
    element.addEventListener('cancel', event => { event.preventDefault(); finish(null); });
    form.append(label, error, save, cancel); element.append(form); element.showModal();
    input.focus(); input.select();
  });
}
