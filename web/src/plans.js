// One atomic compare-and-swap keeps a second tab from silently replacing a plan.
export async function localPlans(expected, next) {
  const db = await new Promise((resolve, reject) => {
    const request = indexedDB.open("vault-editor-blueprints", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("plans");
    request.onerror = () => reject(request.error);
    request.onblocked = () => {
      request.onsuccess = () => request.result.close();
      reject(new Error("Storage blocked"));
    };
    request.onsuccess = () => resolve(request.result);
  });
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction("plans", next ? "readwrite" : "readonly");
      const store = tx.objectStore("plans");
      const read = store.get("v1");
      tx.onabort = () => reject(tx.error);
      read.onsuccess = () => {
        if (next && (read.result ?? "{}") === expected) store.put(next, "v1");
      };
      tx.oncomplete = () => resolve(read.result ?? "{}");
    });
  } finally {
    db.close();
  }
}
