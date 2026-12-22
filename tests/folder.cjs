const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const {build, rank, fileAction} = require("node:vm").runInNewContext(
    readFileSync("src/bin/folder.js","utf8") + "\n({build,rank,fileAction})", {TextDecoder,URL}
);
async function verify() {
    const pdf = new File(["unindexed"],"Rayhaan Elixir.pdf");
    pdf.webkitRelativePath = "Documents/Receipts/" + pdf.name;
    const {docs,skipped} = await build([pdf,new File(["rayhaan café"],"notes.md"),new File([new Uint8Array([255])],"invalid.txt")]);
    assert.equal(skipped,1);
    const hits = rank(docs,"rayhaan elixir");
    assert.equal(hits.length,2);
    assert.equal(hits[0].doc.path,pdf.webkitRelativePath);
    assert.equal(hits[0].score,2);
    assert.equal(rank(docs,"unindexed").length,0);
    assert.equal(rank(docs,"CAFE\u0301")[0].doc.path,"notes.md");
    assert.equal(rank(docs,"invalid").length,1);
    assert.equal(hits[0].doc.file,pdf);
    for (const [file,type] of [
        [pdf,"application/pdf"],[docs[1].file,"text/plain;charset=utf-8"],
        [new File(["image"],"test.JPG"),"image/jpeg"],
        [new File(["office"],"notes.docx"),null],
        [new File(["markup"],"index.html"),null]
    ]) {
        const action = fileAction(file);
        try {
            const response = await fetch(action.href);
            assert.equal(response.headers.get("content-type"),type || "application/octet-stream");
            assert.equal(await response.text(),await file.text());
            if (type) assert.equal(action.target,"_blank");
            else assert.equal(action.download,file.name);
        } finally {
            URL.revokeObjectURL(action.href);
        }
    }
    console.log("Folder search passed");
}
verify();

