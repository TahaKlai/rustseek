"use strict";

// Folder mode uses browser File handles only. No request contains a selected file.
const tokens = text => text.normalize("NFC").toLowerCase().normalize("NFC").match(/[\p{L}\p{N}]+/gu) || [];

function rank(files, query) {
    const wanted = new Set(tokens(query));
    const hits = [];
    for (const doc of files) {
        const parts = [];
        let score = 0;
        for (const term of wanted) {
            const count = doc.counts.get(term) || 0;
            if (count) parts.push(term + " × " + count);
            score += count;
        }
        if (score) hits.push({doc, score, parts});
    }
    return hits.sort((a,b) => b.score - a.score || a.doc.path.localeCompare(b.doc.path));
}

async function build(files) {
    const docs = [];
    let skipped = 0;
    let budget = 16 * 1024 * 1024;
    for (const file of files) {
        const counts = new Map();
        function add(text) {
            for (const word of tokens(text)) counts.set(word, (counts.get(word) || 0) + 1);
        }
        add(file.name);
        let text = "";
        if (/\.(txt|md)$/i.test(file.name)) {
            if (file.size > Math.min(budget, 2 * 1024 * 1024)) {
                skipped++;
            } else {
                budget -= file.size;
                try {
                    text = new TextDecoder("utf-8", {fatal:true}).decode(await file.arrayBuffer());
                    add(text);
                } catch {
                    skipped++;
                }
            }
        }
        docs.push({file, path:file.webkitRelativePath || file.name, text, counts});
    }
    return {docs, skipped};
}

// Override browser-supplied MIME types so active documents never render as HTML.
const previews = new Map([
    ["pdf","application/pdf"], ["txt","text/plain;charset=utf-8"],
    ["md","text/plain;charset=utf-8"], ["png","image/png"],
    ["jpg","image/jpeg"], ["jpeg","image/jpeg"], ["gif","image/gif"],
    ["webp","image/webp"], ["avif","image/avif"]
]);

function fileAction(file) {
    const extension = /\.([^.]+)$/.exec(file.name)?.[1].toLowerCase();
    const type = previews.get(extension);
    const blob = file.slice(0, file.size, type || "application/octet-stream");
    const href = URL.createObjectURL(blob);
    return type
        ? {href, target:"_blank", rel:"noopener noreferrer"}
        : {href, download:file.name};
}

if (typeof document !== "undefined") {
    const folder = document.querySelector("#folder");
    const form = document.querySelector("form");
    const input = form.elements.q;
    const results = document.querySelector("#results");
    const scope = document.querySelector("#scope");
    const pick = document.querySelector("#pick");
    let docs = null;

    function append(parent, tag, text) {
        const node = document.createElement(tag);
        node.textContent = text;
        parent.append(node);
        return node;
    }

    const motion = () => typeof matchMedia === "function" &&
        !matchMedia("(prefers-reduced-motion: reduce)").matches;
    const ease = "cubic-bezier(.22,.8,.24,1)";

    // Keep outgoing cards visible during the first part of the incoming fade.
    // Move them outside the live region so they cannot receive clicks or focus.
    function retire(panel) {
        if (!panel.inert && panel.firstElementChild && motion()) {
            const layer = document.createElement("div");
            layer.className = "outgoing";
            layer.inert = true;
            layer.append(...panel.childNodes);

            panel.parentElement.append(layer);
            const fade = layer.animate([
                {opacity:1, transform:"translateY(0)"},
                {opacity:0, transform:"translateY(-8px)"}
            ], {duration:165, easing:"ease-out"});
            fade.onfinish = fade.oncancel = () => layer.remove();
        }
        panel.replaceChildren();
    }

    const brand = document.querySelector(".brand");
    brand.onclick = event => {
        if (!motion() || event.ctrlKey || event.shiftKey || event.metaKey || event.altKey) return;
        event.preventDefault();
        const fade = document.querySelector("main").animate(
            [{opacity:1},{opacity:0,transform:"translateY(-6px)"}],
            {duration:170,easing:"ease-in",fill:"forwards"});
        fade.onfinish = () => location.assign(brand.href);
    };

    const expanding = new WeakMap();
    document.addEventListener("click", event => {
        if (!motion() || event.defaultPrevented || event.button !== 0) return;
        const control = event.target.closest("button, .source, .file-action, article a");
        if (control && !event.target.matches("input")) {
            control.animate([{scale:"1"},{scale:".96",offset:.3},{scale:"1"}],
                {duration:270,easing:"ease-out"});
        }
        const summary = event.target.closest("summary");
        if (!summary) return;
        event.preventDefault();
        const box = summary.parentElement;
        const previous = expanding.get(box);
        const opening = previous ? !previous.opening : !box.open;
        const start = box.getBoundingClientRect().height;
        previous?.animation.cancel();
        box.open = true;
        const end = (opening ? box : summary).getBoundingClientRect().height;
        const animation = box.animate([{height:start+"px"},{height:end+"px"}],
            {duration:300,easing:ease});
        expanding.set(box,{animation,opening});
        animation.onfinish = () => {
            if (expanding.get(box)?.animation !== animation) return;
            box.open = opening;
            expanding.delete(box);
        };
    });

    let localRequest = 0;
    async function sampleSearch() {
        const id = ++localRequest;
        const url = new URL("/",location.origin);
        url.searchParams.set("q",input.value);
        try {
            const response = await fetch(url);
            if (!response.ok) throw new Error("Sample search failed");
            const page = new DOMParser().parseFromString(await response.text(),"text/html");
            if (id !== localRequest) return;
            const next = page.querySelector("#results");
            if (!next) throw new Error("Missing results");
            retire(results);
            results.append(...next.childNodes);
            history.replaceState(null,"",url);
        } catch {
            if (id !== localRequest) return;
            retire(results);
            append(results,"article","Could not load sample results. Please retry.");
        }
    }

    function clearResults() {
        for (const link of results.querySelectorAll("a.file-action")) {
            URL.revokeObjectURL(link.href);
        }
        retire(results);
    }

    function display() {
        clearResults();
        const query = input.value.trim();
        const hits = rank(docs, query);
        if (!hits.length) {
            append(results, "article", query ? "No matching words in this folder. PDF and Office files are searched by filename only." : "Enter a word from a filename or text document.");
            return;
        }
        append(results, "section", "Showing " + Math.min(50,hits.length) + " of " + hits.length + " matches");
        const wanted = new Set(tokens(query));
        for (const {doc, score, parts} of hits.slice(0,50)) {
            const card = append(results,"article","");
            append(card,"strong","Score " + score);
            append(card,"h2",doc.path);
            const words = doc.text.split(/\s+/);
            const at = words.findIndex(word => tokens(word).some(t => wanted.has(t)));
            append(card,"p",at < 0 ? "Filename match" : words.slice(Math.max(0,at-6),at+15).join(" "));
            const action = fileAction(doc.file);
            const link = append(card,"a",action.download ? "Download a copy" : "Open file ↗");
            link.className = "file-action";
            Object.assign(link, action);
            link.setAttribute("aria-label",link.textContent + " " + doc.path);
            if (action.download) append(card,"small"," Open the copy in your desktop app.");
            const details = append(card,"details","");
            append(details,"summary","Why this result?");
            append(details,"p","Filename and text · " + parts.join(" + "));
        }
    }

    const local = document.querySelector("#local");
    const internet = document.querySelector("#internet");

    let online = false;
    const webResults = document.querySelector("#web-results");
    let requestId = 0;
    let pending;
    function cancelPending() {
        if (!pending) return;
        clearTimeout(pending.timer);
        pending.controller.abort();
        pending = null;
    }
    function showLoading() {
        retire(webResults);
        const loader = append(webResults, "div", "");
        loader.className = "loading";
        const track = append(loader, "div", "");
        track.className = "scan";
        track.setAttribute("aria-hidden", "true");
        for (let i = 0; i < 9; i++) append(track,"i","");
        const source = provider.querySelector(":checked").closest("label").querySelector("span").firstChild.textContent;
        append(loader, "span", "Searching " + source + "…");
    }
    const provider = document.querySelector("#provider");
    provider.onchange = () => {
        requestId++;
        cancelPending();
        retire(webResults);
    };

    async function searchInternet(query) {
        const id = ++requestId;
        cancelPending();
        if (query.length > 200) {
            retire(webResults);
            append(webResults,"article","Use a shorter search (200 characters or fewer).");
            return;
        }
        // Keep the previous results visible for quick responses.
        const controller = new AbortController();
        const timer = setTimeout(showLoading, 180);
        pending = {controller, timer};
        try {
            const response = await fetch("/internet?source=" + encodeURIComponent(provider.querySelector(":checked").value) + "&q=" + encodeURIComponent(query), {
                headers: {"X-RustSeek":"internet"}, cache:"no-store", signal:controller.signal
            });
            if (!response.ok) throw new Error("Search failed");
            const groups = await response.json();
            if (id !== requestId) return;
            retire(webResults);
            for (const {source, results: items} of groups) {
                append(webResults,"section",source + " · " + query);
                if (!items || !items.length) {
                    append(webResults,"article",items ? "No matches from this source." : "Source unavailable. Try another source above or retry later.");
                    continue;
                }
                for (const item of items) {
                    if (!item.url) {
                        const answer = append(webResults,"article","");
                        append(answer,"h2",item.title);
                        append(answer,"p",item.description);
                        continue;
                    }
                    const url = new URL(item.url);
                    if (!["https:", "http:"].includes(url.protocol)) continue;
                    const card = append(webResults,"article","");
                    append(card,"small",url.hostname);
                    const heading = append(card,"h2","");
                    const link = append(heading,"a",item.title);
                    Object.assign(link,{href:url.href,target:"_blank",rel:"noopener noreferrer"});
                    if (item.description) append(card,"p",item.description);
                }
            }
        } catch {
            if (id !== requestId) return;
            retire(webResults);
            append(webResults,"article","Could not load results. Check your connection and try again.");
        } finally {
            clearTimeout(timer);
            if (id === requestId) pending = null;
        }
    }

    function setMode(web) {
        if (web === online) return input.focus();
        online = web;
        local.setAttribute("aria-pressed", String(!web));
        internet.setAttribute("aria-pressed", String(web));
        // Both panels occupy the same grid cell, keeping the search field still.
        document.querySelector("#local-tools").inert = web;
        document.querySelector("#local-title").inert = web;
        document.querySelector("#web-note").inert = !web;
        document.querySelector("#web-title").inert = !web;
        results.inert = web;
        webResults.inert = !web;
        input.placeholder = web ? "Search the internet" : "Search your documents";
        input.setAttribute("aria-label", input.placeholder);
        input.focus({preventScroll:true});
    }
    local.onclick = () => setMode(false);
    internet.onclick = () => setMode(true);
    pick.onclick = () => folder.click();
    form.addEventListener("submit", event => {
        if (online) {
            event.preventDefault();
            const query = input.value.trim();
            if (!query) return input.focus();
            return searchInternet(query);
        }
        if (docs === null) {
            event.preventDefault();
            return sampleSearch();
        }
        event.preventDefault();
        display();
    });
    folder.onchange = async () => {
        const files = Array.from(folder.files);
        if (!files.length) return;
        localRequest++;
        folder.value = "";
        pick.disabled = true;
        docs = [];
        clearResults();
        scope.textContent = "Reading filenames and text…";
        try {
            const index = await build(files);
            docs = index.docs;
            const name = docs[0].path.split("/")[0];
            scope.textContent = name + " · " + docs.length + " files" +
                (index.skipped ? " · " + index.skipped + " text files searched by name only (size or read limit)" : "");
            if (!location.search && input.value === "rust ownership") input.value = "";
            display();
            input.focus();
        } finally {
            pick.disabled = false;
        }
    };
}







