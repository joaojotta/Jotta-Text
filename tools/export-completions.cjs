// Regenerate the editor's offline completion vocabulary from the locked tools.
// Keep the lists small enough for synchronous matching in native and WASM builds.
const {createRequire} = require('node:module');
const {writeFileSync} = require('node:fs');
const {resolve} = require('node:path');
const tooling = createRequire(resolve(__dirname, '../vendor/litefront/tooling/package.json'));
const html = tooling('vscode-html-languageservice').getDefaultHTMLDataProvider();
const css = tooling('vscode-css-languageservice').getDefaultCSSDataProvider();
const names = items => items.map(item => item.name);
const words = values => [...new Set(values)].filter(s => s && !/\s/.test(s)).join(' ');
const tags = names(html.provideTags());
const globalAttributes = names(html.provideAttributes('div'));
const properties = css.provideProperties().filter(p => !p.name.startsWith('-'));
const data = {
  tags: words(tags),
  attributes: words(globalAttributes),
  properties: words(names(properties)),
};
for (const tag of tags) {
  const local = names(html.provideAttributes(tag)).filter(a => !globalAttributes.includes(a));
  if (local.length) data['<' + tag] = words(local);
}
for (const property of properties) {
  const values = names(property.values || []).filter(v => !v.startsWith('-'));
  if (values.length) data[property.name + ':'] = words(values);
}
writeFileSync(resolve(__dirname, '../rust/app/assets/completions.json'), JSON.stringify(data, null, 2) + '\n');
