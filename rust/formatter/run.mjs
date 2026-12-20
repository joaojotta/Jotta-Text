import {createInterface} from 'node:readline';
import {format} from './core.js';
const lines = createInterface({input: process.stdin, crlfDelay: Infinity});
lines.once('line', async line => {
  lines.close(); process.stdin.pause();
  try { process.stdout.write(await format(JSON.parse(line)), () => process.exit(0)); }
  catch (error) { process.stderr.write(String(error.message || error), () => process.exit(1)); }
});
