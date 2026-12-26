import {createInterface} from 'node:readline';
const lines = createInterface({input: process.stdin, crlfDelay: Infinity});
lines.once('line', async line => {
  lines.close(); process.stdin.pause();
  try {
    const request = JSON.parse(line);
    const result = request.emmet ? (await import('./emmet.js')).expand(request)
      : await (await import('./core.js')).format(request);
    process.stdout.write(result, () => process.exit(0));
  }
  catch (error) { process.stderr.write(String(error.message || error), () => process.exit(1)); }
});
