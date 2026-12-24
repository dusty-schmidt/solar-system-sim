// Entry point of a gravity helper thread (see gravity-pool.js). Runs as a browser Worker or a Node worker thread.
import { serve } from './gravity-pool.js';

if (typeof process !== 'undefined' && process.versions?.node) (await import('node:worker_threads')).parentPort.once('message', serve);
else self.onmessage = e => serve(e.data);
