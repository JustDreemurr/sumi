import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  AppWindow,
  Check,
  Copy,
  FolderOpen,
  RefreshCw,
  Sparkles,
  Terminal,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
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

export function SourceStage({
  activeTab,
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
    window.setTimeout(() => setCopied(false), 2000);
  };

  return (
    <AnimatePresence mode="wait">
      {activeTab === "window" && (
        <motion.div
          key="window"
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16 }}
        >
          <Card>
            <CardHeader className="flex-row items-center justify-between space-y-0">
              <div>
                <CardTitle>目标游戏窗口</CardTitle>
                <CardDescription>
                  支持 X11 / XWayland 窗口捕获，建议游戏使用原始分辨率窗口化并取消失焦暂停
                </CardDescription>
              </div>
              <Button size="sm" variant="outline" onClick={onRefreshWindows}>
                <RefreshCw
                  className={`h-3.5 w-3.5 ${refreshingWindows ? "animate-spin" : ""}`}
                />
                刷新列表
              </Button>
            </CardHeader>
            <CardContent>
              {windows.length === 0 ? (
                <div className="flex flex-col items-center justify-center rounded-lg border border-dashed border-border bg-muted/30 px-6 py-10 text-center">
                  <AppWindow className="mb-2.5 h-7 w-7 text-muted-foreground" />
                  <div className="text-sm font-medium">
                    {caps?.has_x11 ? "未检测到可捕获窗口" : "当前会话未连接 XWayland"}
                  </div>
                  <p className="mt-1 max-w-sm text-xs text-muted-foreground">
                    {caps?.has_x11
                      ? "请先启动游戏并保持窗口未最小化，或从左侧切换至「独立启动」。"
                      : "请从左侧切换至「独立启动」通过 Gamescope / Xvfb 隔离运行。"}
                  </p>
                </div>
              ) : (
                <div className="overflow-hidden rounded-lg border border-border">
                  <table className="w-full text-left text-xs">
                    <thead>
                      <tr className="border-b border-border bg-muted/40 text-muted-foreground">
                        <th className="w-9 px-3 py-2 font-medium" />
                        <th className="px-3 py-2 font-medium">窗口标题</th>
                        <th className="px-3 py-2 font-medium">窗口 ID</th>
                        <th className="px-3 py-2 text-right font-medium">原始分辨率</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {windows.map((w) => {
                        const selected = selectedWindowId === w.id;
                        return (
                          <tr
                            key={w.id}
                            onClick={() => onSelectWindow(w.id)}
                            className={`transition-colors cursor-pointer ${
                              selected
                                ? "bg-accent/80 text-foreground"
                                : "hover:bg-muted/40 text-foreground/85"
                            }`}
                          >
                            <td className="px-3 py-2.5">
                              <span
                                className={`flex h-4 w-4 items-center justify-center rounded-full border ${
                                  selected
                                    ? "border-primary bg-primary text-primary-foreground"
                                    : "border-muted-foreground/40"
                                }`}
                              >
                                {selected && <Check className="h-2.5 w-2.5 stroke-[3]" />}
                              </span>
                            </td>
                            <td className="max-w-[260px] truncate px-3 py-2.5 font-medium">
                              {w.title}
                            </td>
                            <td className="px-3 py-2.5 font-mono-num text-muted-foreground">
                              0x{w.id.toString(16)}
                            </td>
                            <td className="px-3 py-2.5 text-right">
                              <Badge
                                variant={selected ? "default" : "secondary"}
                                className="font-mono-num"
                              >
                                {w.width} × {w.height}
                              </Badge>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </CardContent>
          </Card>
        </motion.div>
      )}

      {activeTab === "virtual" && (
        <motion.div
          key="virtual"
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16 }}
        >
          <Card>
            <CardHeader>
              <CardTitle>独立虚拟显示器启动</CardTitle>
              <CardDescription>
                在隔离的 Gamescope / Xvfb 显示器中运行游戏并接管输入，适合忽略后台点击的游戏
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="space-y-1.5">
                <Label htmlFor="sumi-game-cmd" className="flex items-center gap-1.5">
                  <Terminal className="h-3.5 w-3.5" />
                  游戏程序或启动命令
                </Label>
                <div className="flex gap-2">
                  <Input
                    id="sumi-game-cmd"
                    value={command}
                    onChange={(e) => onCommandChange(e.target.value)}
                    placeholder="输入可执行路径或命令（.exe 将自动通过 Wine 运行）"
                  />
                  <Button variant="outline" onClick={onBrowseGame}>
                    <FolderOpen className="h-3.5 w-3.5" />
                    浏览
                  </Button>
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="flex items-center justify-between">
                  <Label>虚拟屏幕分辨率</Label>
                  <span className="text-[11px] text-muted-foreground">
                    设为游戏原生尺寸 · 最大 4096×4096
                  </span>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                  {RESOLUTION_PRESETS.map((preset) => (
                    <Button
                      key={preset}
                      size="sm"
                      variant={virtualSize === preset ? "default" : "outline"}
                      onClick={() => onVirtualSizeChange(preset)}
                      className="font-mono-num"
                    >
                      {preset}
                    </Button>
                  ))}
                  <Input
                    aria-label="自定义分辨率"
                    value={virtualSize}
                    onChange={(e) => onVirtualSizeChange(e.target.value)}
                    className="h-7 w-28 font-mono-num text-xs"
                    placeholder="1280x720"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between gap-3 rounded-lg border border-border bg-muted/35 px-3.5 py-3">
                <div className="flex items-start gap-2.5">
                  <Sparkles className="mt-0.5 h-4 w-4 shrink-0 text-sky-500" />
                  <div>
                    <div className="flex items-center gap-2 text-xs font-medium">
                      Gamescope 硬件加速
                      <Badge variant={caps?.has_gamescope ? "sky" : "amber"}>
                        {caps?.has_gamescope ? "零拷贝 DMA-BUF" : "未检测到 gamescope"}
                      </Badge>
                    </div>
                    <p className="mt-0.5 text-[11.5px] text-muted-foreground">
                      关闭时自动回退至 Xvfb。选择 Steam 版 Steins;Gate 可执行文件会自动转交 Steam。
                    </p>
                  </div>
                </div>
                <Switch
                  checked={virtualGpu}
                  onCheckedChange={onVirtualGpuChange}
                  aria-label="启用 Gamescope 硬件加速"
                />
              </div>
            </CardContent>
          </Card>
        </motion.div>
      )}

      {activeTab === "image" && (
        <motion.div
          key="image"
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16 }}
        >
          <Card>
            <CardHeader className="flex-row items-center justify-between space-y-0">
              <div>
                <CardTitle>实时 WebGL2 截图对比工作台</CardTitle>
                <CardDescription>
                  内置与原生渲染器一致的 10 项着色器，拖动中线即时对比对白描边与细节
                </CardDescription>
              </div>
              {imagePreview && (
                <Button size="sm" variant="outline" onClick={onBrowseImage}>
                  <FolderOpen className="h-3.5 w-3.5" />
                  更换图片
                </Button>
              )}
            </CardHeader>
            <CardContent>
              <ScreenshotWorkbench
                preview={imagePreview}
                steps={activeSteps}
                strength={strength}
                targetSize={targetSize}
                onBrowse={onBrowseImage}
              />
            </CardContent>
          </Card>
        </motion.div>
      )}

      {activeTab === "steam" && (
        <motion.div
          key="steam"
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16 }}
        >
          <Card>
            <CardHeader>
              <CardTitle>Steam 启动集成</CardTitle>
              <CardDescription>
                通过 Steam 启动选项接入虚拟显示器，保留 Proton 兼容层与云存档同步
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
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

              <div className="rounded-lg border border-border bg-muted/35 p-3.5">
                <div className="mb-2 flex items-center justify-between text-xs">
                  <span className="font-medium">Steam 启动选项</span>
                  <span className="text-[11px] text-muted-foreground">
                    游戏右键 → 属性 → 通用 → 启动选项
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  <code className="flex-1 truncate rounded-md border border-border bg-background px-3 py-1.5 font-mono-num text-xs">
                    {caps?.steam_launch_option ?? "sumi-steam %command%"}
                  </code>
                  <Button variant="outline" onClick={handleCopy}>
                    {copied ? (
                      <>
                        <Check className="h-3.5 w-3.5 text-emerald-500" />
                        已复制
                      </>
                    ) : (
                      <>
                        <Copy className="h-3.5 w-3.5" />
                        复制
                      </>
                    )}
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
