//! Lightweight IndexedDB offline cache (LORE-BUILD.md §5, Phase 4).
//!
//! Mirrors the next lessons, the study book, and the FSRS review deck into
//! `lore-offline-v1` (`srs_deck`, `study_book`, `lessons` object stores) so the
//! PWA has a durable offline snapshot alongside `localStorage`.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "
export function lore_idb_put(storeName, key, value) {
    try {
        if (typeof indexedDB === 'undefined') return;
        const req = indexedDB.open('lore-offline-v1', 1);
        req.onupgradeneeded = (ev) => {
            const db = ev.target.result;
            for (const name of ['srs_deck', 'study_book', 'lessons']) {
                if (!db.objectStoreNames.contains(name)) {
                    db.createObjectStore(name);
                }
            }
        };
        req.onsuccess = (ev) => {
            try {
                const db = ev.target.result;
                const tx = db.transaction(storeName, 'readwrite');
                tx.objectStore(storeName).put(value, key);
            } catch (_) {}
        };
    } catch (_) {}
}
")]
extern "C" {
    fn lore_idb_put(store_name: &str, key: &str, value: &str);
}

/// Mirror a JSON snapshot into an IndexedDB object store (fire-and-forget).
pub fn mirror_json(store_name: &str, key: &str, json: &str) {
    lore_idb_put(store_name, key, json);
}
