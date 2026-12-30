import { useMemo, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  AppWindow,
  Check,
  Copy,
  FolderOpen,
  Info,
  RefreshCw,
  ScanSearch,
  Sparkles,
  Terminal,
  Wrench,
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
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
  winePrefix: string;
  onWinePrefixChange: (v: string) => void;
  onBrowseWinePrefix: () => void;
  protonPath: string;
  onProtonPathChange: (v: string) => void;
  onBrowseProtonPath: () => void;
  protonRunners: string[];
  autoSkipLauncher: boolean;
  onAutoSkipLauncherChange: (v: boolean) => void;
  launcherSizeRatio: number;
  onLauncherSizeRatioChange: (v: number) => void;

  imagePreview: ImagePreviewData | null;
  onBrowseImage: () => void;
  activeSteps: Step[];
  strength: number;
  targetSize: Size2D;

  steamId: string;
  steamSizeOverride: string;
  onSteamSizeOverrideChange: (size: string) => void;
  onSteamIdChange: (v: string) => void;
  onCopySteamOption: (text: string) => void;
}

const RATIO_PRESETS = [65, 80, 90] as const;
const STEAM_SIZE_CHOICES = ["auto", "1920x1080", "1280x720", "1600x900"] as const;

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
  winePrefix,
  onWinePrefixChange,
  onBrowseWinePrefix,
  protonPath,
  onProtonPathChange,
  onBrowseProtonPath,
  protonRunners,
  autoSkipLauncher,
  onAutoSkipLauncherChange,
  launcherSizeRatio,
  onLauncherSizeRatioChange,
  imagePreview,
  onBrowseImage,
  activeSteps,
  strength,
  targetSize,
  steamId,
  steamSizeOverride,
  onSteamSizeOverrideChange,
  onSteamIdChange,
  onCopySteamOption,
}: SourceStageProps) {
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  const baseLaunchOption = caps?.steam_launch_option ?? "sumi-steam %command%";
  const steamCommandLine = useMemo(() => {
    const envs: string[] = [];
    if (steamSizeOverride !== "auto") {
      envs.push(`SUMI_SIZE=${steamSizeOverride}`);
    }
    if (!virtualGpu) {
      envs.push("SUMI_GAMESCOPE=0");
    }
    return envs.length > 0 ? `${envs.join(" ")} ${baseLaunchOption}` : baseLaunchOption;
  }, [steamSizeOverride, virtualGpu, baseLaunchOption]);

  const thresholdPreview = useMemo(() => {
    const parts = virtualSize.split("x").map(Number);
    if (parts.length === 2 && parts[0] > 0 && parts[1] > 0) {
      const mw = Math.round((parts[0] * launcherSizeRatio) / 100);
      const mh = Math.round((parts[1] * launcherSizeRatio) / 100);
      return `${mw}×${mh}`;
    }
    return `${launcherSizeRatio}%`;
  }, [virtualSize, launcherSizeRatio]);

  const looksLikeSteamPath = command.toLowerCase().includes("steamapps/common/");

  const handleCopy = (key: string, text: string) => {
    onCopySteamOption(text);
    setCopiedKey(key);
    window.setTimeout(() => setCopiedKey(null), 2000);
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
                      ? "请先启动游戏并保持窗口未最小化，或从左侧切换至「独立启动 / Steam 游戏」。"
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
                在隔离的 Gamescope / Xvfb 显示器中运行游戏并接管输入，自动区分启动器与游戏本体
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

                {looksLikeSteamPath && (
                  <div className="mt-2 rounded-lg border border-sky-500/30 bg-sky-500/8 p-3 text-xs">
                    <div className="flex items-start gap-2">
                      <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-sky-500" />
                      <div className="min-w-0 flex-1 space-y-2">
                        <p className="text-foreground/90">
                          检测到 Steam 库内程序。带 Steamworks DRM 的游戏直接用 Wine 启动可能转跳至宿主 Steam，建议在 Steam 属性「启动选项」中填入下方参数行以由 Proton 反向接入虚拟屏：
                        </p>
                        <div className="flex items-center gap-2">
                          <Input
                            readOnly
                            value={steamCommandLine}
                            onFocus={(e) => e.currentTarget.select()}
                            className="h-7 font-mono-num text-[11.5px]"
                          />
                          <Button
                            size="sm"
                            variant="outline"
                            onClick={() => handleCopy("virtual-steam", steamCommandLine)}
                          >
                            {copiedKey === "virtual-steam" ? (
                              <>
                                <Check className="h-3 w-3 text-emerald-500" />
                                已复制
                              </>
                            ) : (
                              <>
                                <Copy className="h-3 w-3" />
                                复制
                              </>
                            )}
                          </Button>
                        </div>
                      </div>
                    </div>
                  </div>
                )}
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

              {/* Wine Prefix & Proton Runner */}
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                <div className="space-y-1.5">
                  <Label htmlFor="sumi-wine-prefix" className="flex items-center gap-1.5">
                    <FolderOpen className="h-3.5 w-3.5" />
                    Wine 前缀（WINEPREFIX / compatdata）
                  </Label>
                  <div className="flex gap-1.5">
                    <Input
                      id="sumi-wine-prefix"
                      value={winePrefix}
                      onChange={(e) => onWinePrefixChange(e.target.value)}
                      placeholder="留空默认 ~/.wine（Proton 可选 compatdata 或 pfx）"
                      className="font-mono-num text-xs"
                    />
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={onBrowseWinePrefix}
                      className="h-8 shrink-0 px-2.5"
                    >
                      选择
                    </Button>
                  </div>
                </div>

                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <Label htmlFor="sumi-proton-path" className="flex items-center gap-1.5">
                      <Wrench className="h-3.5 w-3.5" />
                      Proton / Wine 路径
                    </Label>
                    {protonRunners.length > 0 && (
                      <Select
                        value={
                          protonPath === ""
                            ? "__system__"
                            : protonRunners.includes(protonPath)
                              ? protonPath
                              : undefined
                        }
                        onValueChange={(v) =>
                          onProtonPathChange(v === "__system__" ? "" : v)
                        }
                      >
                        <SelectTrigger className="h-6 w-auto max-w-[160px] gap-1 px-2 text-[11px]">
                          <SelectValue placeholder="快速选择已安装 Proton" />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem value="__system__">系统默认 Wine</SelectItem>
                          {protonRunners.map((r) => (
                            <SelectItem key={r} value={r}>
                              {r.split("/").pop() ?? r}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    )}
                  </div>
                  <div className="flex gap-1.5">
                    <Input
                      id="sumi-proton-path"
                      value={protonPath}
                      onChange={(e) => onProtonPathChange(e.target.value)}
                      placeholder="留空使用系统 wine（支持 Proton 目录或 proton/wine 路径）"
                      className="font-mono-num text-xs"
                    />
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={onBrowseProtonPath}
                      className="h-8 shrink-0 px-2.5"
                    >
                      选择
                    </Button>
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                {/* Gamescope toggle */}
                <div className="flex items-start justify-between gap-3 rounded-lg border border-border bg-muted/35 p-3">
                  <div className="flex items-start gap-2.5">
                    <Sparkles className="mt-0.5 h-4 w-4 shrink-0 text-sky-500" />
                    <div>
                      <div className="flex flex-wrap items-center gap-1.5 text-xs font-medium">
                        Gamescope 硬件加速
                        <Badge variant={caps?.has_gamescope ? "sky" : "amber"}>
                          {caps?.has_gamescope ? "DMA-BUF" : "未安装"}
                        </Badge>
                      </div>
                      <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                        关闭时回退至 Xvfb。Gamescope 模式下支持零拷贝导入与自动切窗。
                      </p>
                    </div>
                  </div>
                  <Switch
                    checked={virtualGpu}
                    onCheckedChange={onVirtualGpuChange}
                    aria-label="启用 Gamescope 硬件加速"
                  />
                </div>

                {/* Two-stage Launcher Detection */}
                <div className="flex flex-col justify-between gap-2.5 rounded-lg border border-border bg-muted/35 p-3">
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex items-start gap-2.5">
                      <ScanSearch className="mt-0.5 h-4 w-4 shrink-0 text-emerald-500" />
                      <div>
                        <div className="flex flex-wrap items-center gap-1.5 text-xs font-medium">
                          自动识别启动器
                          <Badge variant="emerald" className="font-mono-num">
                            ≥ {thresholdPreview}
                          </Badge>
                        </div>
                        <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                          小于阈值的 Launcher 窗口原样直通且不全屏；进入游戏本体后自动全屏缩放（F9 可手动切换）。
                        </p>
                      </div>
                    </div>
                    <Switch
                      checked={autoSkipLauncher}
                      onCheckedChange={onAutoSkipLauncherChange}
                      aria-label="自动识别启动器并跳过缩放"
                    />
                  </div>

                  {autoSkipLauncher && (
                    <div className="flex items-center justify-between gap-2 border-t border-border/60 pt-2">
                      <span className="text-[11px] text-muted-foreground">判定尺寸阈值</span>
                      <div className="flex items-center gap-1">
                        {RATIO_PRESETS.map((r) => (
                          <Button
                            key={r}
                            size="sm"
                            variant={launcherSizeRatio === r ? "default" : "outline"}
                            onClick={() => onLauncherSizeRatioChange(r)}
                            className="h-6 px-2 font-mono-num text-[11px]"
                          >
                            {r}%
                          </Button>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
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
              <CardTitle>Steam 启动参数与集成</CardTitle>
              <CardDescription>
                将下方 sumi-steam 参数行粘贴至 Steam 游戏「属性 → 通用 → 启动选项」，即可在保留 Proton 与云存档的同时自动进入虚拟屏与两阶段启动器识别
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              {/* Exposed copyable sumi-steam launch option builder */}
              <div className="space-y-3 rounded-lg border border-border bg-muted/35 p-3.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <Label className="text-foreground">Steam 启动选项参数行</Label>
                  <div className="flex items-center gap-1">
                    {STEAM_SIZE_CHOICES.map((sz) => (
                      <Button
                        key={sz}
                        size="sm"
                        variant={steamSizeOverride === sz ? "default" : "outline"}
                        onClick={() => onSteamSizeOverrideChange(sz)}
                        className="h-6 px-2 font-mono-num text-[11px]"
                      >
                        {sz === "auto" ? `跟随配置 (${virtualSize})` : sz}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <Input
                    readOnly
                    aria-label="Steam 启动参数行"
                    value={steamCommandLine}
                    onFocus={(e) => e.currentTarget.select()}
                    className="h-9 font-mono-num text-xs"
                  />
                  <Button
                    variant="default"
                    onClick={() => handleCopy("steam-main", steamCommandLine)}
                  >
                    {copiedKey === "steam-main" ? (
                      <>
                        <Check className="h-3.5 w-3.5" />
                        已复制
                      </>
                    ) : (
                      <>
                        <Copy className="h-3.5 w-3.5" />
                        复制参数
                      </>
                    )}
                  </Button>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border/60 pt-2.5 text-xs">
                  <div className="flex items-center gap-2 text-muted-foreground">
                    <ScanSearch className="h-3.5 w-3.5 text-emerald-500" />
                    <span>
                      启动器自动直通（尺寸阈值{" "}
                      <span className="font-mono-num text-foreground">{launcherSizeRatio}%</span>
                      ，进入游戏本体后自动全屏缩放）
                    </span>
                  </div>
                  <Switch
                    checked={autoSkipLauncher}
                    onCheckedChange={onAutoSkipLauncherChange}
                    aria-label="Steam 模式自动识别启动器"
                  />
                </div>
              </div>

              {/* Steam App ID Quick Launch */}
              <div className="space-y-1.5">
                <Label htmlFor="sumi-steam-id">快捷拉起 Steam App ID（可选）</Label>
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
                <p className="text-[11px] text-muted-foreground">
                  在 Steam 设置好上述启动参数后，直接从 Steam 点「开始游戏」或点击右上角「通过 Steam 启动」均会生效。
                </p>
              </div>
            </CardContent>
          </Card>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
