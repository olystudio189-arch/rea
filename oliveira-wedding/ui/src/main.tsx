import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

type Dec = { rating?: number; label?: string; pick?: number };
const LABELS: Record<string, string> = { "6": "Red", "7": "Yellow", "8": "Green", "9": "Blue" };
type Photo = { path: string; file_name: string; camera: string; iso?: number; shutter?: string; fnumber?: string };

function Thumb({ photo, selected, dec, onClick }: { photo: Photo; selected: boolean; dec?: Dec; onClick: () => void }) {
  const [src, setSrc] = useState<string>();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // carrega só quando entra na tela
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting) { invoke<string>("thumbnail", { path: photo.path }).then(setSrc).catch(() => {}); io.disconnect(); }
    }, { rootMargin: "400px" });
    if (ref.current) io.observe(ref.current);
    return () => io.disconnect();
  }, [photo.path]);
  return (
    <div ref={ref} onClick={onClick} style={{ aspectRatio: "3/2", background: "#222", outline: selected ? "3px solid #e0b84a" : "none", position: "relative", cursor: "pointer" }}>
      {src && <img src={src} style={{ width: "100%", height: "100%", objectFit: "cover" }} />}
      {dec && <span style={{ position: "absolute", right: 4, top: 2, fontSize: 12, color: dec.pick === -1 ? "#f66" : "#fc4", textShadow: "0 0 3px #000" }}>{dec.pick === 1 ? "⚑ " : dec.pick === -1 ? "✖ " : ""}{dec.rating ? "★".repeat(dec.rating) : ""}{dec.label ? " ● " + dec.label : ""}</span>}
      <span style={{ position: "absolute", left: 4, bottom: 2, fontSize: 11, color: "#fff", textShadow: "0 0 3px #000" }}>{photo.file_name}</span>
    </div>
  );
}

function App() {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [sel, setSel] = useState(0);
  const [dec, setDec] = useState<Record<string, Dec>>({});
  const pick = async () => {
    const dir = await open({ directory: true });
    if (typeof dir === "string") { setPhotos(await invoke<Photo[]>("scan_folder", { dir })); setSel(0); }
  };
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight") setSel((s) => Math.min(s + 1, photos.length - 1));
      const p = photos[sel];
      if (p) {
        let d: Dec | undefined;
        if (e.key === "p" || e.key === "P") d = { pick: 1 };
        else if (e.key === "x" || e.key === "X") d = { pick: -1 };
        else if (e.key === "u" || e.key === "U") d = { pick: 0 };
        else if (/^[0-5]$/.test(e.key)) d = { rating: Number(e.key) };
        else if (LABELS[e.key]) d = { label: LABELS[e.key] };
        if (d) {
          const merged = { ...dec[p.path], ...d };
          setDec((m) => ({ ...m, [p.path]: merged }));
          invoke("save_decision", { path: p.path, ...merged }).catch(console.error);
        }
      }
      if (e.key === "ArrowLeft") setSel((s) => Math.max(s - 1, 0));
    };
    window.addEventListener("keydown", h); return () => window.removeEventListener("keydown", h);
  }, [photos, sel, dec]);
  const cur = photos[sel];
  return (
    <div style={{ fontFamily: "system-ui", background: "#111", color: "#eee", minHeight: "100vh" }}>
      <header style={{ padding: 10, display: "flex", gap: 12, alignItems: "center" }}>
        <b>Oliveira Wedding</b><button onClick={pick}>Abrir pasta…</button>
        <span>{photos.length} fotos</span>
        {cur && <span style={{ opacity: 0.7 }}>{cur.camera} · ISO {cur.iso ?? "?"} · {cur.shutter ?? "?"} · f/{cur.fnumber ?? "?"}</span>}
      </header>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(200px,1fr))", gap: 4, padding: 4 }}>
        {photos.map((p, i) => <Thumb key={p.path} photo={p} selected={i === sel} dec={dec[p.path]} onClick={() => setSel(i)} />)}
      </div>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
