import expandAbbreviation, {extract} from './lib/emmet.js';

// Only the current line up to the caret is needed. Convert JS string offsets
// to Unicode scalar counts before passing them back to the Rust editor.
export function expand({line, syntax, indent, newline}) {
  if (line.length > 4096 || line.includes('\0')) throw new Error('Invalid Emmet input');
  const type = syntax === 'css' ? 'stylesheet' : 'markup';
  const match = extract(line, line.length, {type});
  if (!match || match.abbreviation.length > 512 || line[match.start - 1] === '<')
    throw new Error('No Emmet abbreviation at the caret');
  const output = expandAbbreviation(match.abbreviation, {
    type, syntax, maxRepeat: 200, options: {
      'jsx.enabled': syntax === 'jsx',
      'output.indent': indent, 'output.baseIndent': line.match(/^[ \t]*/)[0],
      'output.newline': newline, 'output.field': (_, value) => '\0' + value + '\0',
    },
  });
  if (!output || output.length > 512 * 1024) throw new Error('Invalid Emmet expansion');
  const fields = [];
  const parts = output.split('\0');
  let offset = 0;
  for (const [i, part] of parts.entries()) {
    const end = offset + Array.from(part).length;
    if (i % 2) fields.push([offset, end]);
    offset = end;
  }
  return JSON.stringify({remove: Array.from(line.slice(match.start)).length, text: parts.join(''), fields});
}
