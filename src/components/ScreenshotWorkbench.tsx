import { useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { FolderOpen, Image as ImageIcon, MoveHorizontal, ZoomIn, ZoomOut } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { WebGLPreviewEngine } from "@/lib/webglPreview";
import type { ImagePreviewData, Size2D, Step } from "@/types/sumi";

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

  useEffect(() => {
    const engine = engineRef.current;
    if (!engine || !loaded) return;
    engine.runChain(steps, targetSize);
    engine.present(strength, split, zoom, pan.x, pan.y);
  }, [steps, targetSize, loaded, strength, split, zoom, pan]);

  useEffect(() => {
    const engine = engineRef.current;
    if (!engine || !loaded) return;
    engine.present(strength, split, zoom, pan.x, pan.y);
  }, [strength, split, zoom, pan, loaded]);

  const updateSplitFromClientX = (clientX: number) => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    setSplit(Math.min(0.98, Math.max(0.02, (clientX - rect.left) / rect.width)));
  };

  if (!preview) {
    return (
      <motion.button
        type="button"
        onClick={onBrowse}
        whileHover={{ scale: 1.005 }}
        whileTap={{ scale: 0.99 }}
        className="group flex h-[238px] w-full flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border bg-[#0e131b]/80 p-6 text-center transition-colors hover:border-primary/45 cursor-pointer"
      >
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-primary/28 bg-primary/10 text-primary transition-transform duration-300 group-hover:scale-105">
          <ImageIcon className="h-6 w-6" />
        </div>
        <div>
          <div className="text-sm font-medium text-foreground">
            选择游戏截图以实时对比滤镜效果
          </div>
          <div className="mt-1 text-xs text-muted-foreground">
            支持 PNG · JPG · WebP · BMP · 预览内即时运行 Anime4K / CAS / Lanczos WebGL2 管线
          </div>
        </div>
        <Badge variant="default" className="mt-1 rounded-lg px-3 py-1 text-xs">
          浏览本地图片
        </Badge>
      </motion.button>
    );
  }

  return (
    <div className="flex flex-col gap-2.5">
      <div className="flex items-center justify-between gap-2 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium text-foreground" title={preview.path}>
            {preview.path.split("/").pop()}
          </span>
          <Badge variant="default" className="shrink-0 rounded-md px-1.5 py-0 font-mono-num">
            {preview.width}×{preview.height}
          </Badge>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  const next = zoom === 1 ? 2 : zoom === 2 ? 3 : 1;
                  setZoom(next);
                  if (next === 1) setPan({ x: 0, y: 0 });
                }}
                className="h-7 px-2 font-mono-num text-[11px]"
              >
                {zoom > 1 ? <ZoomOut className="h-3 w-3" /> : <ZoomIn className="h-3 w-3" />}
                {zoom}×
              </Button>
            </TooltipTrigger>
            <TooltipContent>切换细节放大倍率（放大后可拖动画布）</TooltipContent>
          </Tooltip>
          <Button size="sm" variant="outline" onClick={onBrowse} className="h-7 px-2.5 text-[11.5px]">
            <FolderOpen className="h-3 w-3 text-primary" />
            更换
          </Button>
        </div>
      </div>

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
        className="relative h-[206px] w-full overflow-hidden rounded-xl border border-border bg-[#0b0e13]"
      >
        {glError ? (
          <div className="flex h-full items-center justify-center text-xs text-destructive">
            {glError}
          </div>
        ) : (
          <canvas ref={canvasRef} className="block h-full w-full" />
        )}

        <Badge
          variant="secondary"
          className="pointer-events-none absolute top-2.5 left-2.5 rounded-md bg-[#0b0f16]/80 backdrop-blur-md"
        >
          原图
        </Badge>
        <Badge
          variant="default"
          className="pointer-events-none absolute top-2.5 right-2.5 rounded-md bg-[#0b0f16]/80 backdrop-blur-md"
        >
          滤镜 · {strength}%
        </Badge>

        <div
          style={{ left: `${split * 100}%` }}
          onPointerDown={(e) => {
            e.stopPropagation();
            (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
            setDraggingSplit(true);
          }}
          className="group absolute inset-y-0 z-10 w-6 -translate-x-1/2 cursor-ew-resize"
        >
          <div className="mx-auto h-full w-[1.5px] bg-primary shadow-[0_0_12px_rgba(142,232,202,0.85)]" />
          <motion.div
            animate={{ scale: draggingSplit ? 1.15 : 1 }}
            transition={{ type: "spring", stiffness: 500, damping: 28 }}
            className="absolute top-1/2 left-1/2 flex h-7 w-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-primary/70 bg-[#101924]/92 text-[#b8fce5] shadow-[0_4px_16px_rgba(0,0,0,0.6)] backdrop-blur-md"
          >
            <MoveHorizontal className="h-3.5 w-3.5" />
          </motion.div>
        </div>
      </div>
    </div>
  );
}
