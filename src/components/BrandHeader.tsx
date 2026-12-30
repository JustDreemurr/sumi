import { motion } from "framer-motion";
import { Cpu, Layers, Radio, Sparkles } from "lucide-react";
import type { SystemCapabilities, ViewerStatsEvent } from "../types/sumi";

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
    <header className="flex shrink-0 items-center justify-between border-b border-white/[0.06] px-6 py-3.5">
      <div className="flex items-center gap-3.5">
        {/* Custom Sumi Ink-Aperture Emblem */}
        <motion.div
          whileHover={{ rotate: 90, scale: 1.04 }}
          transition={{ type: "spring", stiffness: 300, damping: 20 }}
          className="relative flex h-9 w-9 items-center justify-center rounded-xl border border-[#8ee8ca]/30 bg-gradient-to-br from-[#192634] to-[#0f1620] shadow-[0_0_24px_-6px_rgba(142,232,202,0.45)]"
        >
          <svg viewBox="0 0 32 32" className="h-5 w-5" fill="none">
            <circle
              cx="16"
              cy="16"
              r="11"
              stroke="#8ee8ca"
              strokeWidth="1.8"
              strokeOpacity="0.9"
            />
            <path
              d="M16 5 A11 11 0 0 1 27 16 L16 27 Z"
              fill="#8ee8ca"
              fillOpacity="0.22"
            />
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
            <h1 className="text-[19px] font-semibold tracking-tight text-[#eef7f4]">
              Sumi
            </h1>
            <span className="text-sm font-medium tracking-widest text-[#8ee8ca]/90">
              映窗
            </span>
            <span className="rounded-md border border-[#8ee8ca]/20 bg-[#8ee8ca]/8 px-1.5 py-0.5 font-mono-num text-[10px] font-medium text-[#8ee8ca]">
              v2.0 · Rust
            </span>
          </div>
          <p className="text-[11.5px] text-[#7c8ea4]">
            Linux 视觉小说实时超分与着色器滤镜工作台
          </p>
        </div>
      </div>

      {/* Live Environment / Session Telemetry Pills */}
      <div className="flex items-center gap-2">
        {viewerRunning ? (
          <motion.div
            initial={{ opacity: 0, scale: 0.92 }}
            animate={{ opacity: 1, scale: 1 }}
            className="flex items-center gap-2.5 rounded-full border border-[#8ee8ca]/35 bg-[#8ee8ca]/12 px-3 py-1.5"
          >
            <span className="relative flex h-2 w-2">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#8ee8ca] opacity-75" />
              <span className="relative inline-flex h-2 w-2 rounded-full bg-[#8ee8ca]" />
            </span>
            <span className="font-mono-num text-xs font-medium text-[#c8fdec]">
              {stats
                ? `${stats.backend} · ${stats.src_w}×${stats.src_h} → ${stats.dst_w}×${stats.dst_h} · ${stats.render_fps} FPS`
                : "映窗运行中"}
            </span>
            <button
              type="button"
              onClick={onStopViewer}
              className="rounded-full bg-white/10 px-2 py-0.5 text-[11px] text-[#eaf2f7] transition-colors hover:bg-[#f07d87]/30 hover:text-[#ffd6d9] cursor-pointer"
            >
              结束
            </button>
          </motion.div>
        ) : (
          caps && (
            <div className="flex items-center gap-1.5 text-[11.5px]">
              <span
                className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 ${
                  caps.has_gamescope
                    ? "border-[#7ec2f8]/25 bg-[#7ec2f8]/8 text-[#a6d5fc]"
                    : "border-white/8 bg-white/[0.03] text-[#75869b]"
                }`}
              >
                <Sparkles className="h-3 w-3" />
                {caps.has_gamescope ? "Gamescope 就绪" : "无 Gamescope"}
              </span>
              <span
                className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 ${
                  caps.has_x11
                    ? "border-[#8ee8ca]/22 bg-[#8ee8ca]/8 text-[#a7ecd4]"
                    : "border-white/8 bg-white/[0.03] text-[#75869b]"
                }`}
              >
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
              </span>
              <span className="hidden sm:inline-flex items-center gap-1.5 rounded-full border border-white/8 bg-white/[0.03] px-2.5 py-1 text-[#8da0b5]">
                <Cpu className="h-3 w-3" />
                OpenGL 3.3
              </span>
            </div>
          )
        )}
      </div>
    </header>
  );
}
