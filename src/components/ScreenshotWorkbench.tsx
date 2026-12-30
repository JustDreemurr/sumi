import { useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { FolderOpen, Image as ImageIcon, MoveHorizontal, ZoomIn, ZoomOut } from "lucide-react";
import { WebGLPreviewEngine } from "../lib/webglPreview";
import type { ImagePreviewData, Size2D, Step } from "../types/sumi";
import { Button } from "./ui/Button";

interface ScreenshotWorkbenchProps {
  preview: ImagePreviewData | null;
  steps: Step[];
  strength: number;
  targetSize: Size2D;
  onBrowse: () => void;
}

export function ScreenshotWorkbench({
  preview,
  steps,
  strength,
  targetSize,
  onBrowse,
}: ScreenshotWorkbenchProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const engineRef = useRef<WebGLPreviewEngine | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const [split, setSplit] = useState(0.5);
  const [draggingSplit, setDraggingSplit] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [panning, setPanning] = useState(false);
  const panOrigin = useRef({ x: 0, y: 0, px: 0, py: 0 });
  const [loaded, setLoaded] = useState(false);
  const [glError, setGlError] = useState<string | null>(null);

  // Initialize WebGL2 engine when canvas mounts
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !preview) return;

    let engine: WebGLPreviewEngine;
    try {
      engine = new WebGLPreviewEngine(canvas);
      engineRef.current = engine;
      setGlError(null);
    } catch (e) {
      setGlError(e instanceof Error ? e.message : "WebGL2 预览不可用");
      return;
    }

    const img = new Image();
    img.onload = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const rect = canvas.getBoundingClientRect();
      canvas.width = Math.max(2, Math.round(rect.width * dpr));
      canvas.height = Math.max(2, Math.round(rect.height * dpr));
      engine.uploadImage(img);
      engine.runChain(steps, targetSize);
      engine.present(strength, split, zoom, pan.x, pan.y);
      setLoaded(true);
    };
    img.src = preview.data_url;

    const ro = new ResizeObserver(() => {
      const rect = canvas.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = Math.max(2, Math.round(rect.width * dpr));
      const h = Math.max(2, Math.round(rect.height * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        engine.present(strength, split, zoom, pan.x, pan.y);
      }
    });
    ro.observe(canvas);

    return () => {
      ro.disconnect();
      engine.dispose();
      engineRef.current = null;
      setLoaded(false);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [preview?.data_url]);

  // Re-run shader chain when steps or targetSize change
  useEffect(() => {
    const engine = engineRef.current;
    if (!engine || !loaded) return;
    engine.runChain(steps, targetSize);
    engine.present(strength, split, zoom, pan.x, pan.y);
  }, [steps, targetSize, loaded, strength, split, zoom, pan]);

  // Present immediately when split / strength / zoom / pan update
  useEffect(() => {
    const engine = engineRef.current;
    if (!engine || !loaded) return;
    engine.present(strength, split, zoom, pan.x, pan.y);
  }, [strength, split, zoom, pan, loaded]);

  const updateSplitFromClientX = (clientX: number) => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    const next = (clientX - rect.left) / rect.width;
    setSplit(Math.min(0.98, Math.max(0.02, next)));
  };

  if (!preview) {
    return (
      <motion.button
        type="button"
        onClick={onBrowse}
        whileHover={{ scale: 1.005, borderColor: "rgba(142,232,202,0.45)" }}
        whileTap={{ scale: 0.99 }}
        className="group flex h-[238px] w-full flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-white/15 bg-[#10151e]/80 p-6 text-center transition-colors cursor-pointer"
      >
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-[#8ee8ca]/25 bg-[#8ee8ca]/10 text-[#8ee8ca] transition-transform duration-300 group-hover:scale-105">
          <ImageIcon className="h-6 w-6" />
        </div>
        <div>
          <div className="text-sm font-medium text-[#e6eff5]">
            选择游戏截图以实时对比滤镜效果
          </div>
          <div className="mt-1 text-xs text-[#7d8fa4]">
            支持 PNG · JPG · WebP · BMP · 预览内即时运行 Anime4K / CAS / Lanczos WebGL2 管线
          </div>
        </div>
        <span className="mt-1 rounded-lg border border-white/12 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-[#b5f5df] group-hover:bg-[#8ee8ca]/15">
          浏览本地图片
        </span>
      </motion.button>
    );
  }

  return (
    <div className="flex flex-col gap-2.5">
      <div className="flex items-center justify-between gap-2 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium text-[#d8e5f0]" title={preview.path}>
            {preview.path.split("/").pop()}
          </span>
          <span className="shrink-0 rounded-md bg-white/[0.06] px-1.5 py-0.5 font-mono-num text-[11px] text-[#8ee8ca]">
            {preview.width}×{preview.height}
          </span>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <button
            type="button"
            onClick={() => {
              const next = zoom === 1 ? 2 : zoom === 2 ? 3 : 1;
              setZoom(next);
              if (next === 1) setPan({ x: 0, y: 0 });
            }}
            className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-[#1a2230] px-2 py-1 font-mono-num text-[11px] text-[#b9cadb] transition-colors hover:border-[#8ee8ca]/35 hover:text-[#d6fff0] cursor-pointer"
            title="切换细节放大倍率"
          >
            {zoom > 1 ? <ZoomOut className="h-3 w-3" /> : <ZoomIn className="h-3 w-3" />}
            {zoom}×
          </button>
          <Button size="sm" variant="secondary" onClick={onBrowse} className="h-7 px-2.5 text-[11.5px]">
            <FolderOpen className="h-3 w-3" />
            更换
          </Button>
        </div>
      </div>

      {/* Live WebGL2 Split Comparator */}
      <div
        ref={containerRef}
        onPointerMove={(e) => {
          if (draggingSplit) {
            updateSplitFromClientX(e.clientX);
          } else if (panning && zoom > 1) {
            const rect = containerRef.current?.getBoundingClientRect();
            if (!rect) return;
            const dx = (e.clientX - panOrigin.current.x) / (rect.width * zoom);
            const dy = (e.clientY - panOrigin.current.y) / (rect.height * zoom);
            const lim = (1 - 1 / zoom) * 0.5;
            setPan({
              x: Math.max(-lim, Math.min(lim, panOrigin.current.px - dx)),
              y: Math.max(-lim, Math.min(lim, panOrigin.current.py - dy)),
            });
          }
        }}
        onPointerUp={() => {
          setDraggingSplit(false);
          setPanning(false);
        }}
        onPointerLeave={() => {
          setDraggingSplit(false);
          setPanning(false);
        }}
        onPointerDown={(e) => {
          if (zoom > 1 && !draggingSplit) {
            setPanning(true);
            panOrigin.current = { x: e.clientX, y: e.clientY, px: pan.x, py: pan.y };
          }
        }}
        className="relative h-[206px] w-full overflow-hidden rounded-xl border border-white/12 bg-[#0b0e13]"
      >
        {glError ? (
          <div className="flex h-full items-center justify-center text-xs text-[#f07d87]">
            {glError}
          </div>
        ) : (
          <canvas ref={canvasRef} className="h-full w-full block" />
        )}

        {/* Corner labels */}
        <span className="pointer-events-none absolute top-2.5 left-2.5 rounded-md border border-white/10 bg-[#0b0f16]/75 px-2 py-0.5 text-[10.5px] font-medium text-[#b2c2d4] backdrop-blur-md">
          原图
        </span>
        <span className="pointer-events-none absolute top-2.5 right-2.5 rounded-md border border-[#8ee8ca]/30 bg-[#0b0f16]/75 px-2 py-0.5 text-[10.5px] font-medium text-[#a5f5d9] backdrop-blur-md">
          滤镜 · {strength}%
        </span>

        {/* Interactive Split Divider Line */}
        <div
          style={{ left: `${split * 100}%` }}
          onPointerDown={(e) => {
            e.stopPropagation();
            (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
            setDraggingSplit(true);
          }}
          className="group absolute inset-y-0 z-10 w-6 -translate-x-1/2 cursor-ew-resize"
        >
          <div className="mx-auto h-full w-[1.5px] bg-[#8ee8ca] shadow-[0_0_12px_rgba(142,232,202,0.85)]" />
          <motion.div
            animate={{ scale: draggingSplit ? 1.15 : 1 }}
            transition={{ type: "spring", stiffness: 500, damping: 28 }}
            className="absolute top-1/2 left-1/2 flex h-7 w-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-[#8ee8ca]/70 bg-[#101924]/92 text-[#b8fce5] shadow-[0_4px_16px_rgba(0,0,0,0.6)] backdrop-blur-md"
          >
            <MoveHorizontal className="h-3.5 w-3.5" />
          </motion.div>
        </div>
      </div>
    </div>
  );
}
