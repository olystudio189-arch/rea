import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

type Photo = { path: string; file_name: string; camera: string; iso?: number; shutter?: string; fnumber?: string };

function Thumb({ photo, selected, onClick }: { photo: Photo; selected: boolean; onClick: () => void }) {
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
      <span style={{ position: "absolute", left: 4, bottom: 2, fontSize: 11, color: "#fff", textShadow: "0 0 3px #000" }}>{photo.file_name}</span>
    </div>
  );
}

function App() {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [sel, setSel] = useState(0);
  const pick = async () => {
    const dir = await open({ directory: true });
    if (typeof dir === "string") { setPhotos(await invoke<Photo[]>("scan_folder", { dir })); setSel(0); }
  };
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight") setSel((s) => Math.min(s + 1, photos.length - 1));
      if (e.key === "ArrowLeft") setSel((s) => Math.max(s - 1, 0));
    };
    window.addEventListener("keydown", h); return () => window.removeEventListener("keydown", h);
  }, [photos.length]);
  const cur = photos[sel];
  return (
    <div style={{ fontFamily: "system-ui", background: "#111", color: "#eee", minHeight: "100vh" }}>
      <header style={{ padding: 10, display: "flex", gap: 12, alignItems: "center" }}>
        <b>Oliveira Wedding</b><button onClick={pick}>Abrir pasta…</button>
        <span>{photos.length} fotos</span>
        {cur && <span style={{ opacity: 0.7 }}>{cur.camera} · ISO {cur.iso ?? "?"} · {cur.shutter ?? "?"} · f/{cur.fnumber ?? "?"}</span>}
      </header>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(200px,1fr))", gap: 4, padding: 4 }}>
        {photos.map((p, i) => <Thumb key={p.path} photo={p} selected={i === sel} onClick={() => setSel(i)} />)}
      </div>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
