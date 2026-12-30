import { motion } from "framer-motion";
import { Cpu, Layers, Radio, Sparkles } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { SystemCapabilities, ViewerStatsEvent } from "@/types/sumi";

interface BrandHeaderProps {
  caps: SystemCapabilities | null;
  viewerRunning: boolean;
  stats: ViewerStatsEvent | null;
  onStopViewer: () => void;
}

export function BrandHeader({
  caps,
  viewerRunning,
  stats,
  onStopViewer,
}: BrandHeaderProps) {
  return (
    <header className="flex shrink-0 items-center justify-between border-b border-border/80 px-6 py-3.5">
      <div className="flex items-center gap-3.5">
        <motion.div
          whileHover={{ rotate: 90, scale: 1.05 }}
          transition={{ type: "spring", stiffness: 320, damping: 20 }}
          className="relative flex h-9 w-9 items-center justify-center rounded-xl border border-primary/35 bg-gradient-to-br from-[#192634] to-[#0f1620] shadow-[0_0_24px_-6px_rgba(142,232,202,0.45)]"
        >
          <svg viewBox="0 0 32 32" className="h-5 w-5" fill="none">
            <circle cx="16" cy="16" r="11" stroke="#8ee8ca" strokeWidth="1.8" strokeOpacity="0.9" />
            <path d="M16 5 A11 11 0 0 1 27 16 L16 27 Z" fill="#8ee8ca" fillOpacity="0.22" />
            <line
              x1="10"
              y1="22"
              x2="22"
              y2="10"
              stroke="#c6faea"
              strokeWidth="1.8"
              strokeLinecap="round"
            />
          </svg>
        </motion.div>

        <div>
          <div className="flex items-baseline gap-2.5">
            <h1 className="text-[19px] font-semibold tracking-tight text-foreground">Sumi</h1>
            <span className="text-sm font-medium tracking-widest text-primary">映窗</span>
            <Badge variant="default" className="rounded-md px-1.5 py-0 font-mono-num text-[10px]">
              v2.0 · Rust
            </Badge>
          </div>
          <p className="text-[11.5px] text-muted-foreground">
            Linux 视觉小说实时超分与着色器滤镜工作台
          </p>
        </div>
      </div>

      <div className="flex items-center gap-2">
        {viewerRunning ? (
          <motion.div
            initial={{ opacity: 0, scale: 0.92 }}
            animate={{ opacity: 1, scale: 1 }}
            className="flex items-center gap-2.5 rounded-full border border-primary/35 bg-primary/12 py-1 pr-1.5 pl-3"
          >
            <span className="relative flex h-2 w-2">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-primary opacity-75" />
              <span className="relative inline-flex h-2 w-2 rounded-full bg-primary" />
            </span>
            <span className="font-mono-num text-xs font-medium text-[#c8fdec]">
              {stats
                ? `${stats.backend} · ${stats.src_w}×${stats.src_h} → ${stats.dst_w}×${stats.dst_h} · ${stats.render_fps} FPS`
                : "映窗运行中"}
            </span>
            <Button
              size="sm"
              variant="destructive"
              onClick={onStopViewer}
              className="h-6 rounded-full px-2.5 text-[11px]"
            >
              结束
            </Button>
          </motion.div>
        ) : (
          caps && (
            <div className="flex items-center gap-1.5">
              <Tooltip>
                <TooltipTrigger asChild>
                  <Badge variant={caps.has_gamescope ? "info" : "secondary"} className="py-1">
                    <Sparkles className="h-3 w-3" />
                    {caps.has_gamescope ? "Gamescope 就绪" : "无 Gamescope"}
                  </Badge>
                </TooltipTrigger>
                <TooltipContent>
                  {caps.has_gamescope
                    ? "独立启动模式可使用 Gamescope 硬件加速与零拷贝 DMA-BUF"
                    : "未检测到 gamescope，独立启动将使用 Xvfb"}
                </TooltipContent>
              </Tooltip>

              <Tooltip>
                <TooltipTrigger asChild>
                  <Badge variant={caps.has_x11 ? "default" : "secondary"} className="py-1">
                    {caps.has_wayland ? (
                      <Layers className="h-3 w-3" />
                    ) : (
                      <Radio className="h-3 w-3" />
                    )}
                    {caps.has_wayland
                      ? caps.has_x11
                        ? "Wayland + XWayland"
                        : "原生 Wayland"
                      : caps.has_x11
                        ? "X11"
                        : "无显示会话"}
                  </Badge>
                </TooltipTrigger>
                <TooltipContent>配置文件：{caps.config_path}</TooltipContent>
              </Tooltip>

              <Badge variant="secondary" className="hidden py-1 sm:inline-flex">
                <Cpu className="h-3 w-3" />
                OpenGL 3.3
              </Badge>
            </div>
          )
        )}
      </div>
    </header>
  );
}
