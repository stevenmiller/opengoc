// Small search over the index MkDocs builds. Every word typed must appear; headings count most.
(() => {
  const script = document.currentScript;
  const base = new URL(".", script.src);
  const form = document.getElementById("search");
  const box = form.querySelector("input");
  const list = document.getElementById("results");
  let index;
  form.hidden = false;

  const load = () => index ??= fetch(new URL("search/search_index.json", base))
    .then(r => { if (!r.ok) throw new Error(r.status); return r.json(); })
    .then(data => {
      const plain = html => new DOMParser().parseFromString(html, "text/html").body.textContent;
      const titles = {};
      for (const d of data.docs) if (!d.location.includes("#")) titles[d.location] = plain(d.title);
      // A page's own entry repeats its sections, so search the sections.
      return data.docs.filter(d => d.location.includes("#")).map(d => {
        const title = plain(d.title), text = plain(d.text).replace(/\s+/g, " ");
        return { url: d.location, title, text, page: titles[d.location.split("#")[0]] || "OpenGOC",
          t: title.toLowerCase(), b: text.toLowerCase() };
      });
    })
    .catch(e => { index = undefined; throw e; });

  const show = (...nodes) => { list.replaceChildren(...nodes); list.hidden = !nodes.length; };
  const note = text => { const p = document.createElement("p"); p.textContent = text; return p; };

  const search = async () => {
    const query = box.value.trim().toLowerCase();
    if (query.length < 2) return show();
    let docs;
    try { docs = await load(); } catch { return show(note("Search could not load. Try again.")); }
    if (query !== box.value.trim().toLowerCase()) return;
    const words = query.split(/\s+/);
    const hits = docs.filter(d => words.every(w => d.t.includes(w) || d.b.includes(w)))
      .map(d => [words.reduce((n, w) => n + (d.t.includes(w) ? 10 : 0) + Math.min(d.b.split(w).length - 1, 5), 0), d])
      .sort((a, b) => b[0] - a[0]).slice(0, 8);
    if (!hits.length) return show(note("Nothing found."));
    show(...hits.map(([, d]) => {
      const a = document.createElement("a"), b = document.createElement("b"), s = document.createElement("span");
      a.href = new URL(d.url, base);
      b.textContent = d.title === d.page ? d.title : `${d.page}: ${d.title}`;
      // Start the excerpt a little before the first word found, on a whole word.
      const found = words.map(w => d.b.indexOf(w)).filter(i => i >= 0);
      const near = found.length ? Math.min(...found) - 40 : 0;
      const from = near > 0 ? d.text.indexOf(" ", near) + 1 : 0;
      s.textContent = (from ? "…" : "") + d.text.slice(from, from + 130) + (from + 130 < d.text.length ? "…" : "");
      a.append(b, s);
      return a;
    }));
  };
  box.addEventListener("input", search);
  form.addEventListener("submit", async e => { e.preventDefault(); await search(); list.querySelector("a")?.click(); });
  form.addEventListener("keydown", e => { if (e.key === "Escape") { box.value = ""; show(); } });
  list.addEventListener("click", e => { if (e.target.closest("a")) show(); });
  document.addEventListener("click", e => { if (!form.contains(e.target)) show(); });
})();
