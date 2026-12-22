const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const elements = new Map();
function element(key) {
  if (!elements.has(key))
    elements.set(key, {
      setAttribute(name, value) {
        this[name] = value;
      },
      addEventListener(name, handler) {
        this[name] = handler;
      },
      focus() {},
      children: [],
      append(node) {
        this.children.push(node);
      },
      replaceChildren() {
        this.children = [];
      },
      querySelector: element,
    });
  return elements.get(key);
}
const form = element("form");
const q = { value: "rayhaan & café #1", focus() {}, setAttribute() {} };
form.elements = { q };

element(":checked").value = "duck";
element(":checked").closest = () => element("label");
element("span").firstChild = { textContent: "DuckDuckGo" };
const timers = new Set();
const calls = [];
let click;
let replaced;
vm.runInNewContext(fs.readFileSync("src/bin/folder.js", "utf8"), {
  AbortController,
  setTimeout(fn, ms) {
    assert.equal(ms, 180);
    timers.add(fn);
    return fn;
  },
  clearTimeout(fn) {
    timers.delete(fn);
  },
  location: { origin: "http://127.0.0.1:7878" },
  history: {
    replaceState(_, title, url) {
      replaced = url;
    },
  },
  DOMParser: class {
    parseFromString() {
      return { querySelector: () => ({ childNodes: ["new sample"] }) };
    }
  },
  matchMedia: () => ({ matches: false }),
  document: {
    addEventListener(_, handler) {
      click = handler;
    },
    querySelector: element,
    createElement: () => element(Symbol()),
  },
  URL,
  fetch: (url, options) =>
    new Promise((resolve) => calls.push({ url, options, resolve })),
});
const event = {
  preventDefault() {
    this.prevented = true;
  },
};
async function verify() {
  element("#internet").onclick();
  assert.equal(element("#results").inert, true);
  assert.equal(calls.length, 0);
  const old = form.submit(event);
  assert.equal(event.prevented, true);
  const web = element("#web-results");
  assert.equal(web.children.length, 0);
  assert.equal(timers.size, 1);
  for (const fn of timers) fn();
  assert.equal(web.children[0].className, "loading");
  assert.equal(web.children[0].children[0].children.length, 9);
  assert.equal(
    web.children[0].children[1].textContent,
    "Searching DuckDuckGo…",
  );
  assert.equal(
    calls[0].url,
    "/internet?source=duck&q=rayhaan%20%26%20caf%C3%A9%20%231",
  );
  q.value = "rust";
  const fresh = form.submit(event);
  calls[1].resolve({
    ok: true,
    json: async () => [
      {
        source: "Wikipedia",
        results: [
          { title: "Rust", url: "https://example.org/", description: "Test" },
          { title: "Unsafe", url: "javascript:void(0)" },
        ],
      },
    ],
  });
  assert.equal(calls[0].options.signal.aborted, true);
  await fresh;
  assert.equal(timers.size, 0);
  calls[0].resolve({ ok: false });
  await old;
  const panel = element("#web-results");
  assert.equal(panel.children.length, 2);
  assert.equal(
    panel.children[1].children[1].children[0].href,
    "https://example.org/",
  );
  element("#local").onclick();
  assert.equal(q.value, "rust");
  assert.equal(panel.inert, true);
  assert.equal(element("#results").inert, false);
  element("#internet").onclick();
  q.value = "  ";
  form.submit(event);
  assert.equal(calls.length, 2);
  assert.equal(element("#local-tools").inert, true);
  assert.equal(element("#web-note").inert, false);
  element("#local").onclick();
  assert.equal(element("#web-title").inert, true);
  assert.equal(element("#local-tools").inert, false);
  q.value = "rust & ownership";
  const local = form.submit(event);
  assert.equal(calls[2].url.searchParams.get("q"), q.value);
  calls[2].resolve({ ok: true, text: async () => "" });
  await local;
  assert.equal(replaced.searchParams.get("q"), q.value);
  assert.equal(element("#results").children[0], "new sample");
  element("#internet").onclick();
  const instant = form.submit(event);
  calls[3].resolve({ ok: true, json: async () => [] });
  await instant;
  assert.equal(timers.size, 0);
  assert.equal(web.children.length, 0);
  const interrupted = form.submit(event);
  element("#provider").onchange();
  assert.equal(calls[4].options.signal.aborted, true);
  calls[4].resolve({ ok: false });
  await interrupted;
  assert.equal(web.children.length, 0);
  assert.equal(timers.size, 0);
  let current;
  const box = {
    open: false,
    getBoundingClientRect: () => ({ height: 80 }),
    animate() {
      current = {
        cancel() {
          this.cancelled = true;
        },
      };
      return current;
    },
  };
  const summary = {
    parentElement: box,
    getBoundingClientRect: () => ({ height: 20 }),
  };
  const toggle = () =>
    click({
      button: 0,
      preventDefault() {},
      target: { closest: (key) => (key === "summary" ? summary : null) },
    });
  toggle();
  const first = current;
  toggle();
  assert.equal(first.cancelled, true);
  current.onfinish();
  assert.equal(box.open, false);
  toggle();
  current.onfinish();
  assert.equal(box.open, true);
  console.log(
    "Mode transitions, in-place searches and rapid disclosure toggles passed",
  );
}
verify();
