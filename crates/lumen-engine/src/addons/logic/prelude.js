// ADDONS.md §6: `lumen` inside an add-on's logic. Every call but `now` is a host call the engine judges against the
// add-on's grants (addons/logic/host.rs); nothing here reaches the world by itself. Run once per session, before
// logic.js, by sandbox.rs.
(() => {
  "use strict";
  const host = globalThis.__lumen_host;
  const done = globalThis.__lumen_done;
  const nowf = globalThis.__lumen_now;
  delete globalThis.__lumen_host;
  delete globalThis.__lumen_done;
  delete globalThis.__lumen_now;
  const waiting = new Map();
  const ask = (name, args) =>
    new Promise((res, rej) => {
      const id = host(name, JSON.stringify(args === undefined ? null : args));
      waiting.set(id, [res, rej]);
    });
  const freeze = (o) => {
    for (const v of Object.values(o)) if (v && typeof v === "object") freeze(v);
    return Object.freeze(o);
  };
  const lumen = freeze({
    threads: { list: (o) => ask("threads.list", o ?? {}) },
    thread: { read: (id) => ask("thread.read", { id }) },
    post: (threadId, text) => ask("post", { threadId, text }),
    fetch: (url, init) => ask("fetch", { url, init: init ?? {} }),
    files: {
      read: (project, path) => ask("files.read", { project, path }),
      write: (project, path, text) => ask("files.write", { project, path, text }),
      list: (project, glob) => ask("files.list", { project, glob }),
    },
    run: (project, command) => ask("run", { project, command }),
    notify: (title, body, opts) => ask("notify", Object.assign({}, opts ?? {}, { title, body })),
    storage: {
      get: (key) => ask("storage.get", { key }),
      set: (key, value) => ask("storage.set", { key, value }),
      delete: (key) => ask("storage.delete", { key }),
      list: () => ask("storage.list", {}),
    },
    say: (partId, data) => ask("say", { partId, data }),
    log: (text) => {
      ask("log", { text: String(text) }).catch(() => {});
    },
    now: () => nowf(),
  });
  Object.defineProperty(globalThis, "lumen", { value: lumen, writable: false, configurable: false });
  // What the global object held before her logic: never a handler.
  const builtin = new Set(Object.getOwnPropertyNames(globalThis));
  Object.defineProperty(globalThis, "__lumen_answer", {
    value: (id, ok, json) => {
      const w = waiting.get(id);
      if (!w) return;
      waiting.delete(id);
      const v = JSON.parse(json);
      if (ok) w[0](v);
      else w[1](new Error(String(v)));
    },
    writable: false,
    configurable: false,
  });
  Object.defineProperty(globalThis, "__lumen_call", {
    value: (n, name, ev, args) => {
      let f;
      if (!builtin.has(name)) {
        try {
          // Its top-level functions, `var`s and `const`s alike (the script's global scope). The name is a plain
          // JavaScript name: sandbox.rs checks it first.
          f = (0, eval)(name);
        } catch (_) {
          f = undefined;
        }
      }
      if (typeof f !== "function") {
        done(n, false, JSON.stringify("no-handler:" + name));
        return;
      }
      Promise.resolve()
        .then(() => f(JSON.parse(ev), JSON.parse(args)))
        .then(
          (v) => {
            let s;
            try {
              s = JSON.stringify(v === undefined ? null : v);
            } catch (e) {
              done(n, false, JSON.stringify("its answer isn't JSON: " + e));
              return;
            }
            done(n, true, s === undefined ? "null" : s);
          },
          (e) => done(n, false, JSON.stringify(e && e.message !== undefined ? String(e.name || "Error") + ": " + e.message : String(e))),
        );
    },
    writable: false,
    configurable: false,
  });
})();
