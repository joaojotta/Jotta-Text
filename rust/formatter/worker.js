import {format} from './core.js';
self.onmessage = async event => {
  try { self.postMessage({result: await format(event.data)}); }
  catch (error) { self.postMessage({error: String(error.message || error)}); }
};
