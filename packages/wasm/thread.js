const nodeThreads = globalThis.process?.getBuiltinModule?.('node:worker_threads');
const parent = nodeThreads ? nodeThreads.parentPort : globalThis;

function start({ module, memory, at, trapChannel }) {
  let e;
  try {
    e = new WebAssembly.Instance(module, { env: { memory } }).exports;
    e.__stack_pointer.value = at;
    e.__wasm_init_tls(at);
  } catch (err) {
    parent.postMessage({ error: String(err?.message ?? err) });
    return;
  }
  parent.postMessage({ ready: true });
  try {
    e.ink_thread_run();
  } catch (err) {
    if (trapChannel) {
      const channel = new BroadcastChannel(trapChannel);
      channel.postMessage({ message: String(err?.message ?? err) });
      channel.close();
    }
    throw err;
  }
}

if (nodeThreads) parent.once('message', start);
else globalThis.onmessage = ({ data }) => start(data);
