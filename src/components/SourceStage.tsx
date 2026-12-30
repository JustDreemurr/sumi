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
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  RESOLUTION_PRESETS,
  type ImagePreviewData,
  type Size2D,
  type Step,
  type SystemCapabilities,
  type WindowInfo,
} from "@/types/sumi";
import { ScreenshotWorkbench } from "./ScreenshotWorkbench";

export type SourceTab = "window" | "virtual" | "image" | "steam";

interface SourceStageProps {
  activeTab: SourceTab;
  onTabChange: (tab: SourceTab) => void;
  caps: SystemCapabilities | null;

  windows: WindowInfo[];
  selectedWindowId: number | null;
  onSelectWindow: (id: number) => void;
  onRefreshWindows: () => void;
  refreshingWindows: boolean;

  command: string;
  onCommandChange: (v: string) => void;
  onBrowseGame: () => void;
  virtualSize: string;
  onVirtualSizeChange: (v: string) => void;
  virtualGpu: boolean;
  onVirtualGpuChange: (v: boolean) => void;

  imagePreview: ImagePreviewData | null;
  onBrowseImage: () => void;
  activeSteps: Step[];
  strength: number;
  targetSize: Size2D;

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
    <Card className="flex flex-1 flex-col overflow-hidden p-4">
      <Tabs
        value={activeTab}
        onValueChange={(v) => onTabChange(v as SourceTab)}
        className="flex min-h-0 flex-1 flex-col"
      >
        <TabsList className="mb-4 grid w-full grid-cols-4 gap-1">
          {TABS.map((tab) => {
            const Icon = tab.icon;
            const isActive = activeTab === tab.id;
            return (
              <TabsTrigger key={tab.id} value={tab.id}>
                {isActive && (
                  <motion.div
                    layoutId="shadcn-source-tab-pill"
                    transition={{ type: "spring", stiffness: 480, damping: 34 }}
                    className="absolute inset-0 -z-10 rounded-lg border border-primary/32 bg-gradient-to-b from-[#21333b] to-[#17242c] shadow-[0_4px_16px_-4px_rgba(142,232,202,0.28)]"
                  />
                )}
                <Icon className={`h-3.5 w-3.5 ${isActive ? "text-primary" : ""}`} />
                <span>{tab.label}</span>
              </TabsTrigger>
            );
          })}
        </TabsList>

        <div className="relative flex-1 overflow-y-auto pr-0.5">
          <AnimatePresence mode="wait">
            {activeTab === "window" && (
              <motion.div
                key="window"
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.16, ease: "easeOut" }}
                className="flex h-full flex-col gap-3"
              >
                <div className="flex items-center justify-between">
                  <p className="text-xs text-muted-foreground">
                    捕获正在运行的 X11 / XWayland 窗口 · 建议游戏使用原始分辨率窗口化
                  </p>
                  <Button size="sm" variant="outline" onClick={onRefreshWindows}>
                    <RefreshCw
                      className={`h-3.5 w-3.5 text-primary ${
                        refreshingWindows ? "animate-spin" : ""
                      }`}
                    />
                    刷新列表
                  </Button>
                </div>

                {windows.length === 0 ? (
                  <div className="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-border bg-[#0d121a]/70 p-6 text-center">
                    <AppWindow className="mb-2.5 h-8 w-8 text-muted-foreground/60" />
                    <div className="text-sm font-medium text-foreground">
                      {caps?.has_x11 ? "未发现可捕获的游戏窗口" : "当前会话未连接 XWayland"}
                    </div>
                    <p className="mt-1 max-w-xs text-xs leading-relaxed text-muted-foreground">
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
                          className={`flex items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5 text-left transition-colors cursor-pointer ${
                            selected
                              ? "border-primary/48 bg-accent/80 text-accent-foreground"
                              : "border-border/75 bg-[#121822]/70 text-foreground/85 hover:border-border hover:bg-secondary/60"
                          }`}
                        >
                          <div className="min-w-0 flex-1">
                            <div className="truncate text-[13px] font-medium">{w.title}</div>
                            <div className="mt-0.5 font-mono-num text-[11px] text-muted-foreground">
                              XID 0x{w.id.toString(16)}
                            </div>
                          </div>
                          <Badge
                            variant={selected ? "default" : "secondary"}
                            className="shrink-0 rounded-lg px-2 py-0.5 font-mono-num"
                          >
                            {w.width} × {w.height}
                          </Badge>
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
                transition={{ duration: 0.16, ease: "easeOut" }}
                className="flex flex-col gap-3.5"
              >
                <div className="space-y-1.5">
                  <Label htmlFor="sumi-game-cmd" className="flex items-center gap-1.5">
                    <Terminal className="h-3.5 w-3.5 text-primary" />
                    游戏程序或启动命令
                  </Label>
                  <div className="flex gap-2">
                    <Input
                      id="sumi-game-cmd"
                      value={command}
                      onChange={(e) => onCommandChange(e.target.value)}
                      placeholder="游戏路径或命令，含空格的路径请加双引号（.exe 自动经由 Wine 启动）"
                    />
                    <Button variant="outline" onClick={onBrowseGame}>
                      <FolderOpen className="h-3.5 w-3.5 text-primary" />
                      浏览
                    </Button>
                  </div>
                </div>

                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-xs">
                    <Label>虚拟显示器原始分辨率</Label>
                    <span className="text-[11px] text-muted-foreground">
                      设为游戏原生尺寸 · 单边上限 4096
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {RESOLUTION_PRESETS.map((preset) => {
                      const active = virtualSize === preset;
                      return (
                        <Button
                          key={preset}
                          size="sm"
                          variant={active ? "secondary" : "outline"}
                          onClick={() => onVirtualSizeChange(preset)}
                          className={`h-7 px-2.5 font-mono-num text-xs ${
                            active ? "border-primary/45 bg-primary/15 text-[#c8fdec]" : ""
                          }`}
                        >
                          {preset}
                        </Button>
                      );
                    })}
                    <Input
                      aria-label="自定义分辨率"
                      value={virtualSize}
                      onChange={(e) => onVirtualSizeChange(e.target.value)}
                      className="h-7 w-28 px-2 font-mono-num text-xs"
                      placeholder="1280x720"
                    />
                  </div>
                </div>

                <div className="flex items-center justify-between gap-3 rounded-xl border border-border bg-[#0f151f]/90 px-3.5 py-3">
                  <div className="flex items-start gap-2.5">
                    <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[#7ec2f8]/25 bg-[#7ec2f8]/10 text-[#8bc9fa]">
                      <Sparkles className="h-4 w-4" />
                    </div>
                    <div>
                      <div className="flex items-center gap-2 text-[13px] font-medium text-foreground">
                        Gamescope 硬件加速
                        <Badge
                          variant={caps?.has_gamescope ? "default" : "warning"}
                          className="rounded px-1.5 py-0 text-[10px]"
                        >
                          {caps?.has_gamescope ? "零拷贝 DMA-BUF" : "未检测到 gamescope"}
                        </Badge>
                      </div>
                      <p className="mt-0.5 text-[11.5px] text-muted-foreground">
                        关闭时回退至 Xvfb 独立屏幕。Steam 版 Steins;Gate 将自动转交 Steam 启动。
                      </p>
                    </div>
                  </div>
                  <Switch
                    checked={virtualGpu}
                    onCheckedChange={onVirtualGpuChange}
                    aria-label="启用 Gamescope 硬件加速"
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
                transition={{ duration: 0.16, ease: "easeOut" }}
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
                transition={{ duration: 0.16, ease: "easeOut" }}
                className="flex flex-col gap-3.5"
              >
                <div className="space-y-1.5">
                  <Label htmlFor="sumi-steam-id">Steam App ID</Label>
                  <div className="flex gap-2">
                    <Input
                      id="sumi-steam-id"
                      inputMode="numeric"
                      value={steamId}
                      onChange={(e) => onSteamIdChange(e.target.value.replace(/[^0-9]/g, ""))}
                      placeholder="例如 412830"
                      className="font-mono-num"
                    />
                    <Button variant="outline" onClick={() => onSteamIdChange("412830")}>
                      Steins;Gate · 412830
                    </Button>
                  </div>
                </div>

                <div className="rounded-xl border border-primary/22 bg-[#0f1722]/90 p-3.5">
                  <div className="mb-2 flex items-center justify-between text-xs">
                    <span className="font-medium text-primary">
                      Steam 启动选项（启用独立 1080p 虚拟显示器）
                    </span>
                    <span className="text-[11px] text-muted-foreground">
                      右键游戏 → 属性 → 通用
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <code className="flex-1 truncate rounded-lg border border-border bg-[#0a0e14] px-3 py-2 font-mono-num text-xs text-[#9decd2]">
                      {caps?.steam_launch_option ?? "sumi-steam %command%"}
                    </code>
                    <Button variant="outline" onClick={handleCopy}>
                      <AnimatePresence mode="wait" initial={false}>
                        {copied ? (
                          <motion.span
                            key="copied"
                            initial={{ scale: 0.7, opacity: 0 }}
                            animate={{ scale: 1, opacity: 1 }}
                            exit={{ scale: 0.7, opacity: 0 }}
                            className="flex items-center gap-1.5 text-primary"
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
                  <p className="mt-2.5 text-[11.5px] leading-relaxed text-muted-foreground">
                    设置好启动选项后，点击右侧「通过 Steam 启动」即可拉起游戏并在独立虚拟显示器中运行滤镜。运行中的游戏请先保存退出再重启。
                  </p>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      </Tabs>
    </Card>
  );
}
