// Keep the large encrypted payloads out of metadata-only history queries.
function connect() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("vault-editor-history", 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      db.createObjectStore("revisions", { keyPath: "id", autoIncrement: true });
      db.createObjectStore("files");
    };
    request.onerror = () => reject(request.error);
    request.onblocked = () => {
      request.onsuccess = () => request.result.close();
      reject(new Error("History blocked"));
    };
    request.onsuccess = () => resolve(request.result);
  });
}

async function transaction(mode, run) {
  const db = await connect();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(["revisions", "files"], mode);
      tx.onabort = () => reject(tx.error);
      const request = run(tx.objectStore("revisions"), tx.objectStore("files"));
      tx.oncomplete = () => resolve(request.result);
    });
  } finally {
    db.close();
  }
}

export function store(name, parent, bytes) {
  return transaction("readwrite", (revisions, files) => {
    const key = revisions.add({ name, parent, timestamp: Date.now() });
    key.onsuccess = () => files.add(bytes, key.result);
    return key;
  });
}

export function list() {
  return transaction("readonly", (revisions) => revisions.getAll());
}

export function read(id) {
  return transaction("readonly", (_, files) => files.get(id));
}

export function remove(id) {
  return transaction("readwrite", (revisions, files) => {
    files.delete(id);
    return revisions.delete(id);
  });
}
