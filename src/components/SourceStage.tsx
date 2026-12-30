import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  AppWindow,
  Check,
  Copy,
  FolderOpen,
  Gamepad2,
  Image as ImageIcon,
  MonitorPlay,
  RefreshCw,
  Sparkles,
  Terminal,
} from "lucide-react";
import {
  RESOLUTION_PRESETS,
  type ImagePreviewData,
  type Size2D,
  type Step,
  type SystemCapabilities,
  type WindowInfo,
} from "../types/sumi";
import { ScreenshotWorkbench } from "./ScreenshotWorkbench";
import { Button } from "./ui/Button";
import { Switch } from "./ui/Switch";

export type SourceTab = "window" | "virtual" | "image" | "steam";

interface SourceStageProps {
  activeTab: SourceTab;
  onTabChange: (tab: SourceTab) => void;
  caps: SystemCapabilities | null;

  // Window tab
  windows: WindowInfo[];
  selectedWindowId: number | null;
  onSelectWindow: (id: number) => void;
  onRefreshWindows: () => void;
  refreshingWindows: boolean;

  // Virtual tab
  command: string;
  onCommandChange: (v: string) => void;
  onBrowseGame: () => void;
  virtualSize: string;
  onVirtualSizeChange: (v: string) => void;
  virtualGpu: boolean;
  onVirtualGpuChange: (v: boolean) => void;

  // Image tab
  imagePreview: ImagePreviewData | null;
  onBrowseImage: () => void;
  activeSteps: Step[];
  strength: number;
  targetSize: Size2D;

  // Steam tab
  steamId: string;
  onSteamIdChange: (v: string) => void;
  onCopySteamOption: () => void;
}

const TABS: { id: SourceTab; label: string; icon: typeof AppWindow }[] = [
  { id: "window", label: "已有窗口", icon: AppWindow },
  { id: "virtual", label: "独立启动", icon: MonitorPlay },
  { id: "image", label: "截图预览", icon: ImageIcon },
  { id: "steam", label: "Steam", icon: Gamepad2 },
];

export function SourceStage({
  activeTab,
  onTabChange,
  caps,
  windows,
  selectedWindowId,
  onSelectWindow,
  onRefreshWindows,
  refreshingWindows,
  command,
  onCommandChange,
  onBrowseGame,
  virtualSize,
  onVirtualSizeChange,
  virtualGpu,
  onVirtualGpuChange,
  imagePreview,
  onBrowseImage,
  activeSteps,
  strength,
  targetSize,
  steamId,
  onSteamIdChange,
  onCopySteamOption,
}: SourceStageProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    onCopySteamOption();
    setCopied(true);
    window.setTimeout(() => setCopied(false), 2200);
  };

  return (
    <section className="sumi-glass flex flex-1 flex-col overflow-hidden rounded-2xl p-4">
      {/* Spring-Animated Segmented Tab Switcher */}
      <div
        role="tablist"
        aria-label="画面来源"
        className="relative mb-4 grid grid-cols-4 gap-1 rounded-xl border border-white/[0.06] bg-[#0e131b]/90 p-1"
      >
        {TABS.map((tab) => {
          const Icon = tab.icon;
          const isActive = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={isActive}
              onClick={() => onTabChange(tab.id)}
              className={`relative z-10 flex items-center justify-center gap-1.5 rounded-lg py-2 text-[13px] font-medium transition-colors cursor-pointer ${
                isActive ? "text-[#cbffec]" : "text-[#8396ac] hover:text-[#d1dfec]"
              }`}
            >
              {isActive && (
                <motion.div
                  layoutId="source-tab-pill"
                  transition={{ type: "spring", stiffness: 460, damping: 34 }}
                  className="absolute inset-0 -z-10 rounded-lg border border-[#8ee8ca]/32 bg-gradient-to-b from-[#21333b] to-[#17242c] shadow-[0_4px_16px_-4px_rgba(142,232,202,0.28)]"
                />
              )}
              <Icon className={`h-3.5 w-3.5 ${isActive ? "text-[#8ee8ca]" : ""}`} />
              <span>{tab.label}</span>
            </button>
          );
        })}
      </div>

      {/* Animated Tab Body */}
      <div className="relative flex-1 overflow-y-auto pr-0.5">
        <AnimatePresence mode="wait">
          {activeTab === "window" && (
            <motion.div
              key="window"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
              className="flex h-full flex-col gap-3"
            >
              <div className="flex items-center justify-between">
                <p className="text-xs text-[#8b9eb3]">
                  捕获正在运行的 X11 / XWayland 窗口 · 建议游戏使用原始分辨率窗口化
                </p>
                <Button size="sm" variant="secondary" onClick={onRefreshWindows}>
                  <RefreshCw
                    className={`h-3.5 w-3.5 text-[#8ee8ca] ${
                      refreshingWindows ? "animate-spin" : ""
                    }`}
                  />
                  刷新列表
                </Button>
              </div>

              {windows.length === 0 ? (
                <div className="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-white/12 bg-[#0f141d]/70 p-6 text-center">
                  <AppWindow className="mb-2.5 h-8 w-8 text-[#5d7086]" />
                  <div className="text-sm font-medium text-[#d5e2ee]">
                    {caps?.has_x11
                      ? "未发现可捕获的游戏窗口"
                      : "当前会话未连接 XWayland"}
                  </div>
                  <p className="mt-1 max-w-xs text-xs leading-relaxed text-[#7d8fa4]">
                    {caps?.has_x11
                      ? "请先启动游戏并保持窗口未最小化，或切换至「独立启动」在虚拟显示器中运行。"
                      : "请改用「独立启动」通过 Gamescope / Xvfb 隔离运行游戏。"}
                  </p>
                </div>
              ) : (
                <div className="flex flex-1 flex-col gap-2 overflow-y-auto pr-1">
                  {windows.map((w) => {
                    const selected = selectedWindowId === w.id;
                    return (
                      <motion.button
                        key={w.id}
                        type="button"
                        onClick={() => onSelectWindow(w.id)}
                        whileHover={{ x: 2 }}
                        transition={{ type: "spring", stiffness: 500, damping: 32 }}
                        className={`relative flex items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5 text-left transition-colors cursor-pointer ${
                          selected
                            ? "border-[#8ee8ca]/45 bg-[#1a2c31]/85 text-[#e6fff6]"
                            : "border-white/[0.07] bg-[#131924]/70 text-[#cad7e4] hover:border-white/15 hover:bg-[#192130]"
                        }`}
                      >
                        <div className="min-w-0 flex-1">
                          <div className="truncate text-[13px] font-medium">{w.title}</div>
                          <div className="mt-0.5 font-mono-num text-[11px] text-[#788ca2]">
                            XID 0x{w.id.toString(16)}
                          </div>
                        </div>
                        <span
                          className={`shrink-0 rounded-lg border px-2 py-0.5 font-mono-num text-xs ${
                            selected
                              ? "border-[#8ee8ca]/35 bg-[#8ee8ca]/15 text-[#b7fce3]"
                              : "border-white/8 bg-white/[0.04] text-[#9bb0c4]"
                          }`}
                        >
                          {w.width} × {w.height}
                        </span>
                      </motion.button>
                    );
                  })}
                </div>
              )}
            </motion.div>
          )}

          {activeTab === "virtual" && (
            <motion.div
              key="virtual"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
              className="flex flex-col gap-3.5"
            >
              <div>
                <label
                  htmlFor="sumi-game-cmd"
                  className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-[#9fb1c5]"
                >
                  <Terminal className="h-3.5 w-3.5 text-[#8ee8ca]" />
                  游戏程序或启动命令
                </label>
                <div className="flex gap-2">
                  <input
                    id="sumi-game-cmd"
                    type="text"
                    value={command}
                    onChange={(e) => onCommandChange(e.target.value)}
                    placeholder='游戏路径或命令，含空格的路径请加双引号（.exe 自动经由 Wine 启动）'
                    className="h-9 flex-1 rounded-lg border border-white/10 bg-[#0f141d] px-3 text-[13px] text-[#e8f1f8] placeholder:text-[#5c6e84] transition-colors focus:border-[#8ee8ca]/45 focus:outline-none"
                  />
                  <Button variant="secondary" onClick={onBrowseGame}>
                    <FolderOpen className="h-3.5 w-3.5 text-[#8ee8ca]" />
                    浏览
                  </Button>
                </div>
              </div>

              <div>
                <div className="mb-1.5 flex items-center justify-between text-xs">
                  <span className="font-medium text-[#9fb1c5]">虚拟显示器原始分辨率</span>
                  <span className="text-[11px] text-[#6d8096]">设为游戏原生尺寸 · 单边上限 4096</span>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                  {RESOLUTION_PRESETS.map((preset) => {
                    const active = virtualSize === preset;
                    return (
                      <button
                        key={preset}
                        type="button"
                        onClick={() => onVirtualSizeChange(preset)}
                        className={`rounded-lg border px-2.5 py-1 font-mono-num text-xs transition-colors cursor-pointer ${
                          active
                            ? "border-[#8ee8ca]/45 bg-[#8ee8ca]/15 text-[#c5fceb]"
                            : "border-white/8 bg-[#131924] text-[#90a3b8] hover:border-white/18 hover:text-[#dce7f2]"
                        }`}
                      >
                        {preset}
                      </button>
                    );
                  })}
                  <input
                    type="text"
                    aria-label="自定义分辨率"
                    value={virtualSize}
                    onChange={(e) => onVirtualSizeChange(e.target.value)}
                    className="h-7 w-28 rounded-lg border border-white/10 bg-[#0f141d] px-2 font-mono-num text-xs text-[#e8f1f8] focus:border-[#8ee8ca]/45 focus:outline-none"
                    placeholder="1280x720"
                  />
                </div>
              </div>

              {/* Gamescope Hardware Acceleration Card */}
              <div className="flex items-center justify-between gap-3 rounded-xl border border-white/[0.08] bg-[#111722]/90 px-3.5 py-3">
                <div className="flex items-start gap-2.5">
                  <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[#7ec2f8]/25 bg-[#7ec2f8]/10 text-[#8bc9fa]">
                    <Sparkles className="h-4 w-4" />
                  </div>
                  <div>
                    <div className="flex items-center gap-2 text-[13px] font-medium text-[#e5eff7]">
                      Gamescope 硬件加速
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${
                          caps?.has_gamescope
                            ? "bg-[#8ee8ca]/12 text-[#9beed2]"
                            : "bg-[#f3c16c]/14 text-[#f3c16c]"
                        }`}
                      >
                        {caps?.has_gamescope ? "零拷贝 DMA-BUF" : "未检测到 gamescope"}
                      </span>
                    </div>
                    <p className="mt-0.5 text-[11.5px] text-[#7e91a6]">
                      关闭时回退至 Xvfb 独立屏幕。Steam 版 Steins;Gate 将自动转交 Steam 启动。
                    </p>
                  </div>
                </div>
                <Switch
                  checked={virtualGpu}
                  onChange={onVirtualGpuChange}
                  ariaLabel="启用 Gamescope 硬件加速"
                />
              </div>
            </motion.div>
          )}

          {activeTab === "image" && (
            <motion.div
              key="image"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
            >
              <ScreenshotWorkbench
                preview={imagePreview}
                steps={activeSteps}
                strength={strength}
                targetSize={targetSize}
                onBrowse={onBrowseImage}
              />
            </motion.div>
          )}

          {activeTab === "steam" && (
            <motion.div
              key="steam"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
              className="flex flex-col gap-3.5"
            >
              <div>
                <label
                  htmlFor="sumi-steam-id"
                  className="mb-1.5 block text-xs font-medium text-[#9fb1c5]"
                >
                  Steam App ID
                </label>
                <div className="flex gap-2">
                  <input
                    id="sumi-steam-id"
                    type="text"
                    inputMode="numeric"
                    value={steamId}
                    onChange={(e) => onSteamIdChange(e.target.value.replace(/[^0-9]/g, ""))}
                    placeholder="例如 412830"
                    className="h-9 flex-1 rounded-lg border border-white/10 bg-[#0f141d] px-3 font-mono-num text-[13px] text-[#e8f1f8] placeholder:text-[#5c6e84] focus:border-[#8ee8ca]/45 focus:outline-none"
                  />
                  <Button
                    variant="secondary"
                    onClick={() => onSteamIdChange("412830")}
                    title="填入 Steins;Gate App ID"
                  >
                    Steins;Gate · 412830
                  </Button>
                </div>
              </div>

              {/* Copyable Steam Launch Option */}
              <div className="rounded-xl border border-[#8ee8ca]/20 bg-[#101822]/90 p-3.5">
                <div className="mb-2 flex items-center justify-between text-xs">
                  <span className="font-medium text-[#b9f7e1]">
                    Steam 启动选项（启用独立 1080p 虚拟显示器）
                  </span>
                  <span className="text-[11px] text-[#7a8da3]">右键游戏 → 属性 → 通用</span>
                </div>
                <div className="flex items-center gap-2">
                  <code className="flex-1 truncate rounded-lg border border-white/8 bg-[#0a0e14] px-3 py-2 font-mono-num text-xs text-[#9decd2]">
                    {caps?.steam_launch_option ?? "sumi-steam %command%"}
                  </code>
                  <Button size="sm" variant="secondary" onClick={handleCopy} className="h-9 px-3">
                    <AnimatePresence mode="wait" initial={false}>
                      {copied ? (
                        <motion.span
                          key="copied"
                          initial={{ scale: 0.7, opacity: 0 }}
                          animate={{ scale: 1, opacity: 1 }}
                          exit={{ scale: 0.7, opacity: 0 }}
                          className="flex items-center gap-1.5 text-[#8ee8ca]"
                        >
                          <Check className="h-3.5 w-3.5" />
                          已复制
                        </motion.span>
                      ) : (
                        <motion.span
                          key="copy"
                          initial={{ scale: 0.7, opacity: 0 }}
                          animate={{ scale: 1, opacity: 1 }}
                          exit={{ scale: 0.7, opacity: 0 }}
                          className="flex items-center gap-1.5"
                        >
                          <Copy className="h-3.5 w-3.5" />
                          复制
                        </motion.span>
                      )}
                    </AnimatePresence>
                  </Button>
                </div>
                <p className="mt-2.5 text-[11.5px] leading-relaxed text-[#7e91a6]">
                  设置好启动选项后，点击右侧「开始缩放」即可拉起 Steam 游戏并在独立虚拟显示器中运行滤镜。运行中的游戏请先保存退出再重启。
                </p>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </section>
  );
}
