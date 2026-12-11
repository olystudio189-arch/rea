import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./styles.css";

type Dec = { rating?: number | null; label?: string | null; pick?: number | null };
type Info = { path: string; file_name: string; width: number; height: number; camera: string; iso?: number; shutter?: string; fnumber?: string; taken_at?: string };
type Analysis = { info: Info; sharp: number; mean: number; dhash: string };
type Ready = { analysis: Analysis; thumb: string; decision?: Dec };
type Cull = { path: string; group: number; group_size: number; is_best: boolean; blurry: boolean; exposure: string | null; score: number };
type File = { path: string; file_name: string };
type Filter = "all" | "picked" | "dups" | "blurry" | "rejected";

const LABELS: Record<string, string> = { "6": "Red", "7": "Yellow", "8": "Green", "9": "Blue" };
const FILTERS: [Filter, string][] = [["all", "Todas"], ["picked", "Selecionadas"], ["dups", "Duplicadas"], ["blurry", "Borradas"], ["rejected", "Rejeitadas"]];

function App() {
  const [files, setFiles] = useState<File[]>([]);
  const [folder, setFolder] = useState("");
  const [meta, setMeta] = useState<Record<string, Ready>>({});
  const [dec, setDec] = useState<Record<string, Dec>>({});
  const [cull, setCull] = useState<Record<string, Cull>>({});
  const [prog, setProg] = useState({ done: 0, total: 0 });
  const [filter, setFilter] = useState<Filter>("all");
  const [selPath, setSelPath] = useState<string>();
  const [loupe, setLoupe] = useState(false);
  const [big, setBig] = useState<Record<string, string>>({});
  const [toast, setToast] = useState("");
  const buf = useRef<Record<string, Ready>>({});
  const gridRef = useRef<HTMLDivElement>(null);

  // eventos do Rust, agrupados a cada 120 ms para não travar a tela
  useEffect(() => {
    const un = [
      listen<Ready>("photo", (e) => { buf.current[e.payload.analysis.info.path] = e.payload; }),
      listen<{ done: number; total: number }>("progress", (e) => setProg(e.payload)),
    ];
    const t = setInterval(() => {
      const b = buf.current;
      if (!Object.keys(b).length) return;
      buf.current = {};
      setMeta((m) => ({ ...m, ...b }));
      setDec((d) => { const n = { ...d }; for (const [p, r] of Object.entries(b)) if (r.decision && !n[p]) n[p] = r.decision; return n; });
    }, 120);
    return () => { clearInterval(t); un.forEach((u) => u.then((f) => f())); };
  }, []);

  const flash = (s: string) => { setToast(s); setTimeout(() => setToast(""), 2500); };

  const pick = async () => {
    const dir = await open({ directory: true });
    if (typeof dir !== "string") return;
    const list = await invoke<File[]>("list_folder", { dir });
    setFolder(dir); setFiles(list); setMeta({}); setDec({}); setCull({}); setBig({}); setSelPath(list[0]?.path); setLoupe(false); setFilter("all");
    setProg({ done: 0, total: list.length });
    invoke("start_analysis", { paths: list.map((f) => f.path) });
  };

  const analyzing = prog.total > 0 && prog.done < prog.total;
  const hasCull = Object.keys(cull).length > 0;

  const runCull = async () => {
    const items = Object.values(meta).map((r) => ({ path: r.analysis.info.path, taken_at: r.analysis.info.taken_at ?? null, sharp: r.analysis.sharp, mean: r.analysis.mean, dhash: r.analysis.dhash }));
    const res = await invoke<Cull[]>("run_culling", { items });
    setCull(Object.fromEntries(res.map((c) => [c.path, c])));
    const g = new Set(res.filter((c) => c.group_size > 1).map((c) => c.group)).size;
    flash(`Culling: ${g} grupos de parecidas, ${res.filter((c) => c.blurry).length} borradas`);
  };

  // sugestão: melhor de cada grupo = escolhida; borradas e não-melhores de grupos = rejeitadas
  const suggestion = (c: Cull): number | undefined => (c.blurry && !c.is_best ? -1 : c.group_size > 1 ? (c.is_best ? 1 : -1) : c.blurry ? -1 : undefined);
  const accept = async () => {
    const items: { path: string; pick: number; rating?: number | null; label?: string | null }[] = [];
    const nd = { ...dec };
    for (const c of Object.values(cull)) {
      const s = suggestion(c);
      if (s === undefined || (dec[c.path]?.pick ?? 0) !== 0) continue; // não sobrescreve decisão do usuário
      nd[c.path] = { ...nd[c.path], pick: s };
      items.push({ path: c.path, pick: s, rating: nd[c.path].rating, label: nd[c.path].label });
    }
    await invoke("save_decisions", { items });
    setDec(nd);
    flash(`${items.length} sugestões gravadas em XMP`);
  };

  const shown = useMemo(() => files.filter((f) => {
    const d = dec[f.path], c = cull[f.path];
    switch (filter) {
      case "picked": return d?.pick === 1;
      case "rejected": return d?.pick === -1;
      case "dups": return !!c && c.group_size > 1;
      case "blurry": return !!c?.blurry;
      default: return true;
    }
  }), [files, dec, cull, filter]);
  const count = (f: Filter) => files.filter((x) => (f === "picked" ? dec[x.path]?.pick === 1 : f === "rejected" ? dec[x.path]?.pick === -1 : f === "dups" ? (cull[x.path]?.group_size ?? 0) > 1 : f === "blurry" ? !!cull[x.path]?.blurry : true)).length;

  const idx = Math.max(0, shown.findIndex((f) => f.path === selPath));
  const cur = shown[idx];
  const curMeta = cur && meta[cur.path];

  const apply = useCallback((d: Dec) => {
    if (!cur) return;
    const merged = { ...dec[cur.path], ...d };
    setDec((m) => ({ ...m, [cur.path]: merged }));
    invoke("save_decisions", { items: [{ path: cur.path, ...merged }] }).catch(console.error);
  }, [cur, dec]);

  useEffect(() => {
    if (!loupe || !cur) return;
    [0, 1, -1, 2].forEach((o) => { const f = shown[idx + o]; if (f && !big[f.path]) invoke<string>("preview", { path: f.path }).then((u) => setBig((b) => ({ ...b, [f.path]: u }))).catch(() => {}); });
  }, [loupe, idx, shown]);

  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      const cols = gridRef.current ? getComputedStyle(gridRef.current).gridTemplateColumns.split(" ").length : 1;
      const go = (n: number) => { const f = shown[Math.max(0, Math.min(shown.length - 1, n))]; if (f) setSelPath(f.path); e.preventDefault(); };
      const k = e.key;
      if (k === "ArrowRight") go(idx + 1); else if (k === "ArrowLeft") go(idx - 1);
      else if (k === "ArrowDown") go(idx + (loupe ? 1 : cols)); else if (k === "ArrowUp") go(idx - (loupe ? 1 : cols));
      else if (k === "Enter" || k === " " || k === "e" || k === "E") { setLoupe((l) => !l); e.preventDefault(); }
      else if (k === "Escape" || k === "g" || k === "G") setLoupe(false);
      else if (k === "p" || k === "P") apply({ pick: 1 });
      else if (k === "x" || k === "X") apply({ pick: -1 });
      else if (k === "u" || k === "U") apply({ pick: 0 });
      else if (/^[0-5]$/.test(k)) apply({ rating: Number(k) });
      else if (LABELS[k]) apply({ label: LABELS[k] });
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [shown, idx, loupe, apply]);

  useEffect(() => { gridRef.current?.querySelector(".tile.sel")?.scrollIntoView({ block: "nearest" }); }, [selPath, loupe]);

  const c = cur && cull[cur.path];
  const d = cur && dec[cur.path];
  const nPicked = count("picked"), nRej = count("rejected");

  return (
    <div className="app">
      <div className="top">
        <div className="brand">Oliveira <span>Wedding</span></div>
        <button className="primary" onClick={pick}>Abrir pasta…</button>
        <button disabled={!files.length || analyzing} onClick={runCull}>Rodar culling</button>
        <button disabled={!hasCull} onClick={accept}>Aceitar sugestões</button>
        <div className="spacer" />
        {analyzing && <><span style={{ color: "var(--dim)" }}>Analisando {prog.done}/{prog.total}</span><div className="progress"><div style={{ width: `${(100 * prog.done) / prog.total}%` }} /></div></>}
      </div>

      <div className="side">
        <h4>Fotos</h4>
        {FILTERS.map(([f, label]) => (
          <div key={f} className={"filter" + (filter === f ? " on" : "")} onClick={() => setFilter(f)}>
            <span>{label}</span><span className="n">{count(f)}</span>
          </div>
        ))}
        {!hasCull && files.length > 0 && <div className="help" style={{ marginTop: 8 }}>Clique em “Rodar culling” para preencher Duplicadas e Borradas.</div>}
        <h4>Atalhos</h4>
        <div className="help">
          <b>←→↑↓</b> navegar<br /><b>Enter</b> foto grande / grade<br /><b>P</b> escolher · <b>X</b> rejeitar · <b>U</b> limpar<br /><b>0–5</b> estrelas<br /><b>6 7 8 9</b> vermelho amarelo verde azul
        </div>
      </div>

      <div className="main">
        {!files.length ? (
          <div className="empty"><div style={{ fontSize: 18, color: "var(--text)" }}>Nenhuma pasta aberta</div><div>Abra uma pasta com fotos .ARW para começar</div><button className="primary" onClick={pick}>Abrir pasta…</button></div>
        ) : loupe && cur ? (
          <div className="loupe">
            <div className="stage"><img src={big[cur.path] ?? curMeta?.thumb} /></div>
            <div className="strip">{shown.slice(Math.max(0, idx - 6), idx + 12).map((f) => <img key={f.path} className={f.path === cur.path ? "sel" : ""} src={meta[f.path]?.thumb} onClick={() => setSelPath(f.path)} />)}</div>
          </div>
        ) : (
          <div className="grid" ref={gridRef}>
            {shown.map((f) => {
              const m = meta[f.path], dd = dec[f.path], cc = cull[f.path];
              return (
                <div key={f.path} className={"tile" + (f.path === cur?.path ? " sel" : "") + (dd?.pick === -1 ? " rej" : "")} onClick={() => setSelPath(f.path)} onDoubleClick={() => { setSelPath(f.path); setLoupe(true); }}>
                  {m ? <img src={m.thumb} /> : <div className="skeleton" />}
                  <div className="tl">
                    {cc && cc.group_size > 1 && <span className="tag grp">▣ {cc.group_size}</span>}
                    {cc?.is_best && cc.group_size > 1 && <span className="tag best">Melhor</span>}
                    {cc?.blurry && <span className="tag blur">Borrada</span>}
                    {cc?.exposure && <span className="tag expo">{cc.exposure === "dark" ? "Escura" : "Clara"}</span>}
                  </div>
                  <div className="tr">
                    {dd?.pick === 1 && <span className="tag pick">⚑</span>}
                    {dd?.pick === -1 && <span className="tag rej">✖</span>}
                    {!!dd?.rating && <span className="tag pick">{"★".repeat(dd.rating)}</span>}
                    {dd?.label && <span className="tag" style={{ background: dd.label.toLowerCase() === "yellow" ? "#d9b800" : dd.label.toLowerCase() }}>&nbsp;</span>}
                  </div>
                  <div className="name">{f.file_name}</div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <div className="info">
        {cur ? (
          <>
            <h3>{cur.file_name}</h3>
            <div className="sub">{curMeta ? curMeta.analysis.info.camera : "analisando…"}</div>
            {curMeta && (
              <dl>
                <dt>Data</dt><dd>{curMeta.analysis.info.taken_at ?? "—"}</dd>
                <dt>Exposição</dt><dd>ISO {curMeta.analysis.info.iso ?? "?"} · {curMeta.analysis.info.shutter ?? "?"} · f/{curMeta.analysis.info.fnumber ?? "?"}</dd>
                <dt>Preview</dt><dd>{curMeta.analysis.info.width}×{curMeta.analysis.info.height}</dd>
                <dt>Nitidez</dt><dd>{curMeta.analysis.sharp.toFixed(0)}</dd>
                <dt>Brilho</dt><dd>{curMeta.analysis.mean.toFixed(0)} / 255</dd>
              </dl>
            )}
            <dl>
              <dt>Decisão</dt><dd>{d?.pick === 1 ? "⚑ Escolhida" : d?.pick === -1 ? "✖ Rejeitada" : "—"}</dd>
              <dt>Estrelas</dt><dd className="stars">{d?.rating ? "★".repeat(d.rating) : "—"}</dd>
              <dt>Rótulo</dt><dd>{d?.label ?? "—"}</dd>
            </dl>
            {c && (
              <dl>
                <dt>Grupo</dt><dd>{c.group_size > 1 ? `${c.group_size} parecidas` : "sozinha"}</dd>
                <dt>Sugestão</dt><dd>{suggestion(c) === 1 ? "Escolher (melhor do grupo)" : suggestion(c) === -1 ? (c.blurry ? "Rejeitar (borrada)" : "Rejeitar (há melhor)") : "—"}</dd>
                <dt>Pontuação</dt><dd>{c.score.toFixed(2)}</dd>
              </dl>
            )}
          </>
        ) : <div className="sub">Nenhuma foto selecionada</div>}
      </div>

      <div className="status">
        <span>{folder || "—"}</span>
        <span>{files.length} fotos</span>
        <span>{nPicked} escolhidas</span><span>{nRej} rejeitadas</span>
        {files.length > 0 && <span>{shown.length ? idx + 1 : 0} de {shown.length} no filtro</span>}
        <span className="spacer" /><span>Olhos fechados: em breve (precisa de IA)</span>
      </div>
      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
