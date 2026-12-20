import * as prettier from './lib/prettier/standalone.js';
import * as babel from './lib/prettier/plugins/babel.js';
import * as estree from './lib/prettier/plugins/estree.js';
import * as typescript from './lib/prettier/plugins/typescript.js';
import * as html from './lib/prettier/plugins/html.js';
import * as postcss from './lib/prettier/plugins/postcss.js';
import * as markdown from './lib/prettier/plugins/markdown.js';
import * as yaml from './lib/prettier/plugins/yaml.js';
const plugins = [babel, estree, typescript, html, postcss, markdown, yaml];
let php;
export async function format(payload) {
  if (typeof payload.source !== 'string' || new TextEncoder().encode(payload.source).length > 2 * 1024 * 1024)
    throw new Error('The formatter supports documents up to 2 MiB.');
  if (payload.parser === 'php' && !php) {
    globalThis.prettier = prettier;
    await import('./lib/php.js');
    php = globalThis.prettierPlugins.php;
  }
  const bom = payload.source.startsWith('\ufeff') ? '\ufeff' : '';
  return bom + await prettier.format(payload.source.slice(bom.length), {
    parser: payload.parser, tabWidth: payload.tabWidth, useTabs: payload.useTabs,
    endOfLine: payload.source.includes('\r\n') ? 'crlf' : 'lf', phpVersion: '8.4',
    plugins: payload.parser === 'php' ? [...plugins, php] : plugins,
  });
}
