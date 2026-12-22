# RustSeek

A search engine you can inspect. Search a folder of text files and see exactly which words put a result first.

**Rust 2024 · Axum · Tokio · JavaScript · SCSS**

## Why this result ranked first

Try searching for `rust ownership` in the bundled English and French examples.

| Result | rust | ownership | Score |
| --- | ---: | ---: | ---: |
| en/borrowing.txt | 1 | 2 | 3 |
| en/search.md | 2 | 0 | 2 |
| fr/cafe.txt | 1 | 0 | 1 |

The Rust engine builds an inverted index and sums matching term frequencies. A document repeating one term five times can outrank a document containing both terms once. My next experiment is to compare this baseline with BM25 on manually judged queries.

## Three ways to search

| Mode | Where the work happens | What leaves your computer |
| --- | --- | --- |
| CLI and sample preview | Rust indexes local UTF-8 text and Markdown | No query data |
| Folder picker | JavaScript indexes selected files in the browser tab | No file contents |
| Internet | The local server forwards the query to external providers | Search query |

## Try it in PowerShell

From the repository root with stable Rust installed, run

~~~powershell
cargo run -- search ./examples/corpus "rust ownership" --limit 5
cargo run -- search ./examples/corpus "rust ownership" --limit 5 --explain
cargo run -- search ./examples/corpus "CAFÉ" --explain
~~~

The default limit is five. Zero returns no hits. Put personal files under the ignored private/ folder. Use a trusted, stable directory. The loader skips symlinks and Windows reparse points, but does not defend against concurrent filesystem changes. Invalid UTF-8 and unreadable files produce warnings on stderr. Failure to open the root ends the command.

## Trace a query

1. In src/main.rs, run parses the command and calls Index::load in src/loader.rs. Each eligible file goes to Index::insert in src/lib.rs. Its relative path is its ID. Renaming it changes that ID.
2. normalize uses unicode-normalization for canonical composition (NFC) around Unicode lowercasing. terms splits at non-alphanumeric characters. Accents matter. Composed and decomposed French accents match.
3. Index::insert counts tokens and builds one posting per distinct word per document. The posting points into the documents vector and stores the frequency. The vector offset is private and may change between runs.
4. Index::search analyzes the query the same way. A BTreeSet removes duplicates and orders explanations. Any matching term qualifies. In en/borrowing.txt, two occurrences of ownership plus one of rust score three. The other hits score two and one for rust alone.
5. Higher scores come first, then ascending paths for ties. Only the requested hits reach snippet, which selects up to twenty whitespace-separated words around the first match.

For P visited postings and H matching documents, scoring takes expected O(P) time and sorting takes O(H log H), excluding query analysis and excerpt generation. Each invocation rebuilds the index and retains the source text in memory. Raw counts can favor long documents. 

## Rust reading guide

- Ownership moves the String into Document. Like storing a Java String reference, this avoids copying the characters. Rust also prevents using the moved variable afterward.
- A Hit<'a> borrows its path and term names from the index and owns its snippet. The compiler checks that the index outlives those references. Java relies on garbage collection to keep referenced objects alive.
- The Iterator trait gives terms a common interface, similar to Java Iterator. Returning impl Iterator hides the concrete adapter type without requiring dynamic dispatch.
- Search takes &self, a shared borrow. Multiple readers could share the immutable index. This version runs sequentially until measurements justify threads.

## Verify

~~~powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
~~~

## Firefox preview

After building the desktop launcher, double-click **RustSeek.exe** in the project folder to start Firefox without a console window. Click the RustSeek logo to reset the page and clear the selected folder. Repeat launches reuse the running server. Closing the browser leaves it running. End RustSeek.exe in Task Manager to stop it. To rebuild the executable after changes, stop it first and run `./Build-Desktop.ps1` in PowerShell with the Windows SDK and Rust installed. The generated executable is ignored by Git.

To start just the server, run `cargo run --bin preview`. It binds to loopback and searches examples/corpus on every request. Any local user can access the preview. Keep this directory limited to sample documents. Results are capped at 50. The initial search is rust ownership.

### Search your PC in Firefox

Use **Choose folder** and select a directory. JavaScript builds a separate in-tab word index from filenames and UTF-8 TXT/Markdown contents (2 MiB per file, 16 MiB total text input). PDF and Office contents are excluded. The browser supplies the folder listing. Selected files stay in the tab. Refresh clears this index and restores Rust sample search. Reselect the folder after edits. Run `node tests/folder.cjs` with Node 22 to check folder matching.
Folder results offer **Open file** in a new tab for PDF, TXT, Markdown and common raster images. Other formats offer **Download a copy** for desktop apps. Browser settings can cause PDFs to download. The original file is unchanged.


### Internet mode

Local is the default. Internet mode tries DuckDuckGo Instant Answers first. If empty or unavailable, RustSeek reads up to ten organic links from one DuckDuckGo HTML results page. Layout changes and verification challenges can make this fallback unavailable. No result destinations are fetched automatically. Select the alternate source for English Wikipedia and US Google News. To use an optional paid provider for DuckDuckGo web listings, set SERPAPI_API_KEY in the server environment before starting. This sends DuckDuckGo queries through SerpApi and can consume paid credits. Keep keys outside the repository. These sources cover articles and news, so niche product queries may have no results. Selecting a result opens its destination separately. Searches send the submitted query to the named providers through the local server. Folder selection and switching modes alone make no provider requests.

For general web results, supply BRAVE_SEARCH_API_KEY in the server environment before starting the preview. This replaces the Wikipedia and Google News option with Brave Search. Keep the key outside the repository. Provider quotas and charges may apply. The local server is shared with other users on this machine, so use a key only on a trusted machine. Run `node tests/modes.cjs` for offline UI checks.




### Styling and loading states

Edit styles/search.scss, styles/_theme.scss and styles/_loading.scss. Run `npm ci` once, then `npm run styles` and rebuild the Rust binary. The desktop build compiles SCSS automatically when local Sass is installed. Commit the generated src/bin/search.css so Cargo builds also work without Node. The server embeds the stylesheet in the executable.

Internet searches keep the previous results for 180 ms. If still pending, a moving lens shows which source is being searched. Reduced motion uses a static lens. Run `npm test` to check quick responses, slow requests, source changes and cancellation.

