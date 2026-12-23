// IndexedDB checkpoint store (single slot).
function open() {
  return new Promise((res, rej) => {
    const q = indexedDB.open('solar-sim', 1);
    q.onupgradeneeded = () => q.result.createObjectStore('cp');
    q.onsuccess = () => res(q.result); q.onerror = () => rej(q.error);
  });
}
async function tx(mode, fn) {
  const db = await open();
  return new Promise((res, rej) => {
    const t = db.transaction('cp', mode), q = fn(t.objectStore('cp'));
    t.oncomplete = () => { db.close(); res(q.result); };
    t.onerror = t.onabort = () => { db.close(); rej(t.error); };
  });
}
export const saveCheckpoint = s => tx('readwrite', o => o.put(s, 'latest'));
export const loadCheckpoint = () => tx('readonly', o => o.get('latest'));
