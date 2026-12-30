import { useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { Image as ImageIcon, MoveHorizontal, ZoomIn, ZoomOut } from "lucide-react";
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
  const [rendering, setRendering] = useState(false);
  const [glError, setGlError] = useState<string | null>(null);
  const runSeqRef = useRef(0);
  const viewRef = useRef({ strength, split, zoom, pan });

  const present = (engine: WebGLPreviewEngine) => {
    const view = viewRef.current;
    engine.present(view.strength, view.split, view.zoom, view.pan.x, view.pan.y);
  };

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
      try {
        engine.uploadImage(img);
        setLoaded(true);
      } catch (error) {
        setGlError(error instanceof Error ? error.message : "原图上传失败");
      }
    };
    img.onerror = () => setGlError("无法解码预览图片");
    img.src = preview.data_url;

    const ro = new ResizeObserver(() => {
      const rect = canvas.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = Math.max(2, Math.round(rect.width * dpr));
      const h = Math.max(2, Math.round(rect.height * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        present(engine);
      }
    });
    ro.observe(canvas);

    return () => {
      ++runSeqRef.current;
      img.onload = img.onerror = null;
      ro.disconnect();
      engine.dispose();
      engineRef.current = null;
      setRendering(false);
      setLoaded(false);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [preview?.data_url]);

  useEffect(() => {
    const engine = engineRef.current;
    if (!engine || !loaded) return;
    const seq = ++runSeqRef.current;
    setGlError(null);
    setRendering(true);
    void engine
      .runChain(steps, targetSize)
      .then(() => {
        if (runSeqRef.current !== seq) return;
        present(engine);
      })
      .catch((error: unknown) => {
        if (runSeqRef.current !== seq) return;
        setGlError(error instanceof Error ? error.message : "滤镜预览失败");
      })
      .finally(() => {
        if (runSeqRef.current === seq) setRendering(false);
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [steps, targetSize, loaded]);

  useEffect(() => {
    viewRef.current = { strength, split, zoom, pan };
    const engine = engineRef.current;
    if (engine && loaded) present(engine);
  }, [strength, split, zoom, pan, loaded]);

  const updateSplitFromClientX = (clientX: number) => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    setSplit(Math.min(0.98, Math.max(0.02, (clientX - rect.left) / rect.width)));
  };

  if (!preview) {
    return (
      <button
        type="button"
        onClick={onBrowse}
        className="group flex h-[220px] w-full flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed border-border bg-muted/30 p-6 text-center transition-colors hover:border-foreground/35 hover:bg-muted/50 cursor-pointer"
      >
        <div className="flex h-10 w-10 items-center justify-center rounded-lg border border-border bg-background text-foreground shadow-xs">
          <ImageIcon className="h-5 w-5" />
        </div>
        <div>
          <div className="text-sm font-medium">选择游戏截图实时对比滤镜效果</div>
          <div className="mt-0.5 text-xs text-muted-foreground">
            支持 PNG · JPG · WebP · BMP · 界面内实时运行 WebGL2 着色器管线
          </div>
        </div>
        <span className="mt-1 inline-flex h-7 items-center rounded-md border border-border bg-background px-3 text-xs font-medium shadow-xs">
          浏览本地图片
        </span>
      </button>
    );
  }

  return (
    <div className="flex flex-col gap-2.5">
      <div className="flex items-center justify-between gap-2 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium" title={preview.path}>
            {preview.path.split("/").pop()}
          </span>
          <Badge variant="secondary" className="shrink-0 font-mono-num">
            {preview.width}×{preview.height}
          </Badge>
        </div>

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
              className="font-mono-num"
            >
              {zoom > 1 ? <ZoomOut className="h-3.5 w-3.5" /> : <ZoomIn className="h-3.5 w-3.5" />}
              {zoom}×
            </Button>
          </TooltipTrigger>
          <TooltipContent>切换细节放大倍率（放大后可拖动画布）</TooltipContent>
        </Tooltip>
      </div>

      <div
        ref={containerRef}
        onPointerMove={(e) => {
          if (draggingSplit) {
            updateSplitFromClientX(e.clientX);
          } else if (panning && zoom > 1) {
            const rect = containerRef.current?.getBoundingClientRect();
            if (!rect) return;
            const fit = engineRef.current?.viewScale() ?? { x: 1, y: 1 };
            const dx = ((e.clientX - panOrigin.current.x) * fit.x) / (rect.width * zoom);
            const dy = ((e.clientY - panOrigin.current.y) * fit.y) / (rect.height * zoom);
            const limX = Math.max(0, (1 - fit.x / zoom) * 0.5);
            const limY = Math.max(0, (1 - fit.y / zoom) * 0.5);
            setPan({
              x: Math.max(-limX, Math.min(limX, panOrigin.current.px - dx)),
              y: Math.max(-limY, Math.min(limY, panOrigin.current.py - dy)),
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
        className="relative h-[220px] w-full overflow-hidden rounded-lg border border-border bg-zinc-950"
      >
        <canvas ref={canvasRef} className="block h-full w-full" />
        {glError && (
          <div role="alert" className="absolute inset-0 z-20 flex items-center justify-center bg-zinc-950 p-4 text-center text-xs text-zinc-200">
            {glError}
          </div>
        )}

        <Badge
          variant="secondary"
          className="pointer-events-none absolute top-2.5 left-2.5 bg-zinc-900/85 text-zinc-200 backdrop-blur-sm"
        >
          原图
        </Badge>
        <Badge
          variant="default"
          className="pointer-events-none absolute top-2.5 right-2.5 bg-zinc-100/95 text-zinc-950 backdrop-blur-sm"
        >
          {rendering ? "编译管线中..." : `滤镜 · ${strength}%`}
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
          <div className="mx-auto h-full w-[1.5px] bg-white shadow-[0_0_8px_rgba(0,0,0,0.8)]" />
          <motion.div
            animate={{ scale: draggingSplit ? 1.15 : 1 }}
            transition={{ type: "spring", stiffness: 520, damping: 28 }}
            className="absolute top-1/2 left-1/2 flex h-7 w-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-zinc-300 bg-zinc-950 text-white shadow-lg"
          >
            <MoveHorizontal className="h-3.5 w-3.5" />
          </motion.div>
        </div>
      </div>
    </div>
  );
}
