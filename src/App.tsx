import { useCallback, useEffect, useMemo, useState } from "react";
import { MotionConfig } from "framer-motion";
import {
  ArrowUpRight,
  Copy,
  Minus,
  SlidersHorizontal,
  Square,
  X,
} from "lucide-react";
import { toast } from "sonner";
import { AppSidebar } from "@/components/AppSidebar";
import { ChainStudioModal } from "@/components/ChainStudioModal";
import { ControlDock } from "@/components/ControlDock";
import { PipelineRibbon } from "@/components/PipelineRibbon";
import { SourceStage, type SourceTab } from "@/components/SourceStage";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import {
  applyLiveProfile,
  closeWindow,
  copyToClipboard,
  exportProfileToFile,
  getConfig,
  getSystemCapabilities,
  importProfilesFromFile,
  launchViewer,
  listMonitors,
  listProtonRunners,
  listWindows,
  minimizeWindow,
  pickDirectory,
  pickFile,
  pickSaveFile,
  readImagePreview,
  resumeLiveViewer,
  startWindowDragging,
  stopLiveViewer,
  subscribeViewerEvents,
  subscribeWindowMaximized,
  toggleMaximizeWindow,
  updateConfig,
} from "@/lib/tauri";
import type {
  AppConfig,
  ImagePreviewData,
  MonitorInfo,
  Profile,
  Size2D,
  SystemCapabilities,
  ViewerStatsEvent,
  WindowInfo,
} from "@/types/sumi";

interface EditorState {
  open: boolean;
  mode: "edit" | "new" | "duplicate" | "live";
  profileIndex: number;
  profile: Profile;
  inputSize: Size2D;
  targetSize: Size2D;
}

const TAB_TITLES: Record<SourceTab, { title: string; subtitle: string }> = {
  window: { title: "已有窗口捕获", subtitle: "直接接管 X11 / XWayland 游戏窗口并实时超分" },
  virtual: { title: "独立虚拟显示器", subtitle: "通过 Gamescope 或 Xvfb 隔离显示与输入" },
  image: { title: "截图预览工作台", subtitle: "实时对比 Anime4K 与着色器链画质细节" },
  steam: { title: "Steam 启动集成", subtitle: "配合 sumi-steam %command% 无缝接入 Proton 游戏" },
};

export default function App() {
  const [darkMode, setDarkMode] = useState(true);
  const [isMaximized, setIsMaximized] = useState(false);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [caps, setCaps] = useState<SystemCapabilities | null>(null);
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [selectedWindowId, setSelectedWindowId] = useState<number | null>(null);
  const [refreshingWindows, setRefreshingWindows] = useState(false);

  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [selectedMonitor, setSelectedMonitor] = useState(0);
  const [protonRunners, setProtonRunners] = useState<string[]>([]);

  const [activeTab, setActiveTab] = useState<SourceTab>("window");
  const [steamSizeChoice, setSteamSizeChoice] = useState("1920x1080");
  const steamSizeOverride = activeTab === "steam" ? steamSizeChoice : "auto";
  const [command, setCommand] = useState("");
  const [imagePreview, setImagePreview] = useState<ImagePreviewData | null>(null);

  const [launching, setLaunching] = useState(false);
  const [viewerRunning, setViewerRunning] = useState(false);
  const [viewerStats, setViewerStats] = useState<ViewerStatsEvent | null>(null);

  const [editor, setEditor] = useState<EditorState | null>(null);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", darkMode);
  }, [darkMode]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void subscribeWindowMaximized(setIsMaximized).then((u) => {
      unlisten = u;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  const persistConfig = useCallback(async (next: AppConfig) => {
    setConfig(next);
    try {
      const saved = await updateConfig(next);
      setConfig(saved);
    } catch (e) {
      toast.error("保存配置失败", { description: String(e) });
    }
  }, []);

  const refreshWindows = useCallback(async () => {
    setRefreshingWindows(true);
    try {
      const list = await listWindows();
      setWindows(list);
      setSelectedWindowId((prev) =>
        list.some((w) => w.id === prev) ? prev : (list[0]?.id ?? null)
      );
      return list;
    } catch {
      setWindows([]);
      setSelectedWindowId(null);
      return [];
    } finally {
      window.setTimeout(() => setRefreshingWindows(false), 260);
    }
  }, []);

  useEffect(() => {
    let active = true;
    (async () => {
      const [cfg, sysCaps, mons, wins, protons] = await Promise.all([
        getConfig(),
        getSystemCapabilities(),
        listMonitors(),
        refreshWindows(),
        listProtonRunners(),
      ]);
      if (!active) return;
      setConfig(cfg);
      setCaps(sysCaps);
      setMonitors(mons);
      setProtonRunners(protons);

      if (sysCaps.initial_steam_id) {
        setActiveTab("steam");
        setConfig({ ...cfg, steam_id: sysCaps.initial_steam_id });
      } else if (wins.length === 0) {
        setActiveTab("virtual");
      }
    })();
    return () => {
      active = false;
    };
  }, [refreshWindows]);

  useEffect(() => {
    let unlisteners: (() => void)[] = [];
    subscribeViewerEvents({
      onStarted: () => {
        setLaunching(false);
        setViewerRunning(true);
      },
      onOpenEditor: (ev) => {
        setEditor({
          open: true,
          mode: "live",
          profileIndex: ev.profile_index,
          profile: ev.profile,
          inputSize: ev.source_size,
          targetSize: ev.viewport_size,
        });
      },
      onStats: (ev) => setViewerStats(ev),
      onError: (msg) => {
        setLaunching(false);
        toast.warning("映窗提示", { description: msg });
      },
      onClosed: async () => {
        const fresh = await getConfig();
        setConfig(fresh);
      },
      onExited: () => {
        setLaunching(false);
        setViewerRunning(false);
        setViewerStats(null);
        setEditor((cur) => (cur?.mode === "live" ? null : cur));
        void refreshWindows();
      },
    }).then((list) => {
      unlisteners = list;
    });

    return () => {
      for (const u of unlisteners) u();
    };
  }, [refreshWindows]);

  const currentProfile = useMemo<Profile>(() => {
    if (!config || config.profiles.length === 0) {
      return { name: "视觉小说 · 清晰", steps: [] };
    }
    return config.profiles[config.selected] ?? config.profiles[0];
  }, [config]);

  const targetSize = useMemo<Size2D>(() => {
    const m = monitors[selectedMonitor] ?? monitors[0];
    if (!m) return { width: 1920, height: 1080 };
    return { width: m.width, height: m.height };
  }, [monitors, selectedMonitor]);

  const inputSize = useMemo<Size2D>(() => {
    if (activeTab === "image" && imagePreview) {
      return { width: imagePreview.width, height: imagePreview.height };
    }
    if ((activeTab === "virtual" || activeTab === "steam") && config) {
      const resolution = steamSizeOverride === "auto" ? config.virtual_size : steamSizeOverride;
      const parts = resolution.split("x").map(Number);
      if (parts.length === 2 && parts[0] > 0 && parts[1] > 0) {
        return { width: parts[0], height: parts[1] };
      }
    }
    if (activeTab === "window") {
      const w = windows.find((x) => x.id === selectedWindowId);
      if (w) return { width: w.width, height: w.height };
    }
    return { width: 1280, height: 720 };
  }, [activeTab, imagePreview, config, steamSizeOverride, windows, selectedWindowId]);

  const handleBrowseGame = async () => {
    const path = await pickFile("选择游戏程序");
    if (path) setCommand(`"${path}"`);
  };

  const handleBrowseWinePrefix = async () => {
    if (!config) return;
    const dir = await pickDirectory("选择 Wine 前缀或 compatdata 目录");
    if (dir) void persistConfig({ ...config, wine_prefix: dir });
  };

  const handleBrowseProtonPath = async () => {
    if (!config) return;
    const dir = await pickDirectory("选择 Proton 安装目录");
    if (dir) void persistConfig({ ...config, proton_path: dir });
  };

  const handleBrowseImage = async () => {
    const path = await pickFile("选择游戏截图", [
      { name: "图片", extensions: ["png", "jpg", "jpeg", "webp", "bmp"] },
    ]);
    if (!path) return;
    try {
      const data = await readImagePreview(path);
      setImagePreview(data);
      toast.info("已载入实时预览", {
        description: `${data.width}×${data.height} · 可拖动中线对比原图与滤镜`,
      });
    } catch (e) {
      toast.error("无法读取截图", { description: String(e) });
    }
  };

  const openEditor = (mode: "edit" | "new" | "duplicate") => {
    if (!config) return;
    let prof: Profile = structuredClone(currentProfile);
    if (mode === "new") {
      prof = { name: "新方案", steps: [] };
    } else if (mode === "duplicate") {
      prof = { ...prof, name: `${prof.name} · 副本` };
    }
    setEditor({
      open: true,
      mode,
      profileIndex: config.selected,
      profile: prof,
      inputSize,
      targetSize,
    });
  };

  const handleEditorSave = async (updated: Profile) => {
    if (!config || !editor) return;
    if (editor.mode === "live") {
      try {
        await applyLiveProfile(editor.profileIndex, updated);
        const nextProfiles = [...config.profiles];
        nextProfiles[editor.profileIndex] = updated;
        setConfig({ ...config, profiles: nextProfiles, selected: editor.profileIndex });
        setEditor(null);
        toast.success("滤镜链已热更新", { description: updated.name });
      } catch (e) {
        toast.error("热更新失败", { description: String(e) });
      }
      return;
    }

    const nextProfiles = [...config.profiles];
    let nextSelected = config.selected;
    if (editor.mode === "edit") {
      nextProfiles[config.selected] = updated;
    } else {
      nextSelected = nextProfiles.length;
      nextProfiles.push(updated);
    }
    setEditor(null);
    await persistConfig({ ...config, profiles: nextProfiles, selected: nextSelected });
    toast.success("方案已保存", { description: updated.name });
  };

  const handleEditorCancel = async () => {
    const wasLive = editor?.mode === "live";
    setEditor(null);
    if (wasLive) {
      try {
        await resumeLiveViewer();
      } catch {
        // ignore
      }
    }
  };

  const handleImportProfiles = async () => {
    const path = await pickFile("导入缩放方案", [{ name: "JSON", extensions: ["json"] }]);
    if (!path) return;
    try {
      const res = await importProfilesFromFile(path);
      setConfig(res.config);
      if (res.errors.length > 0) {
        const fn = res.added > 0 ? toast.warning : toast.error;
        fn(`已导入 ${res.added} 套方案`, {
          description: `已跳过：\n${res.errors.slice(0, 4).join("\n")}`,
        });
      } else {
        toast.success(`成功导入 ${res.added} 套缩放方案`);
      }
    } catch (e) {
      toast.error("导入失败", { description: String(e) });
    }
  };

  const handleExportProfile = async () => {
    if (!config) return;
    const path = await pickSaveFile("导出当前方案", `${currentProfile.name}.json`, [
      { name: "JSON", extensions: ["json"] },
    ]);
    if (!path) return;
    try {
      await exportProfileToFile(config.selected, path);
      toast.success("方案已导出", { description: path });
    } catch (e) {
      toast.error("导出失败", { description: String(e) });
    }
  };

  const handleDeleteProfile = async () => {
    if (!config) return;
    const removed = currentProfile.name;
    const nextProfiles = config.profiles.filter((_, idx) => idx !== config.selected);
    const nextSelected = Math.min(config.selected, Math.max(0, nextProfiles.length - 1));
    await persistConfig({ ...config, profiles: nextProfiles, selected: nextSelected });
    toast.info("已删除方案", { description: removed });
  };

  const handleLaunch = async () => {
    if (!config) return;
    setLaunching(true);
    try {
      let msg = "";
      if (activeTab === "window") {
        if (!selectedWindowId) throw new Error("请先刷新并选择一个目标游戏窗口");
        msg = await launchViewer({ tab: "window", window_id: selectedWindowId });
      } else if (activeTab === "virtual") {
        msg = await launchViewer({
          tab: "virtual",
          command,
          resolution: config.virtual_size,
          use_gamescope: config.virtual_gpu,
          wine_prefix: config.wine_prefix,
          proton_path: config.proton_path,
        });
      } else if (activeTab === "image") {
        if (!imagePreview) throw new Error("请先选择一张游戏截图");
        msg = await launchViewer({ tab: "image", path: imagePreview.path });
      } else {
        msg = await launchViewer({ tab: "steam", app_id: config.steam_id });
        setLaunching(false);
        toast.info("Steam 启动请求已发送", { description: msg });
        return;
      }
      if (msg && activeTab === "image") toast.success(msg);
    } catch (e) {
      setLaunching(false);
      toast.error("无法启动映窗", {
        description: e instanceof Error ? e.message : String(e),
      });
    }
  };

  const launchLabel =
    activeTab === "steam"
      ? "通过 Steam 启动"
      : activeTab === "image"
        ? "全屏映窗查看"
        : "开始映窗缩放";

  if (!config) {
    return (
      <div className="flex h-full items-center justify-center bg-background text-sm text-muted-foreground">
        正在加载 Sumi · 映窗…
      </div>
    );
  }

  const headerMeta = TAB_TITLES[activeTab];

  return (
    <MotionConfig reducedMotion="user">
      <TooltipProvider delayDuration={200}>
        <div
          className={`flex h-full w-full overflow-hidden bg-background text-foreground ${
            isMaximized ? "" : "border border-border"
          }`}
        >
          {/* shadcn/ui Studio Sidebar */}
          <AppSidebar
            activeTab={activeTab}
            onTabChange={setActiveTab}
            windowCount={windows.length}
            profiles={config.profiles}
            selectedIndex={config.selected}
            onSelectProfile={(idx) => void persistConfig({ ...config, selected: idx })}
            onEditProfile={openEditor}
            onImportProfiles={() => void handleImportProfiles()}
            onExportProfile={() => void handleExportProfile()}
            onDeleteProfile={() => void handleDeleteProfile()}
            caps={caps}
            darkMode={darkMode}
            onToggleTheme={() => setDarkMode((d) => !d)}
          />

          {/* Main Workspace */}
          <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
            {/* Top Command Bar + Frameless Window Controls */}
            <header
              data-tauri-drag-region
              onDoubleClick={(e) => {
                if ((e.target as HTMLElement).closest("button")) return;
                void toggleMaximizeWindow().then(setIsMaximized);
              }}
              onMouseDown={(e) => {
                if (e.button !== 0) return;
                if ((e.target as HTMLElement).closest("button")) return;
                if (e.detail === 1) {
                  void startWindowDragging();
                }
              }}
              className="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-border bg-background/95 pr-3 pl-6 backdrop-blur-sm"
            >
              <div data-tauri-drag-region className="min-w-0">
                <div data-tauri-drag-region className="flex items-center gap-2.5">
                  <h2
                    data-tauri-drag-region
                    className="truncate text-sm font-semibold tracking-tight"
                  >
                    {headerMeta.title}
                  </h2>
                  <Badge variant="secondary" className="hidden sm:inline-flex">
                    {currentProfile.name}
                  </Badge>
                </div>
                <p
                  data-tauri-drag-region
                  className="truncate text-[11.5px] text-muted-foreground"
                >
                  {headerMeta.subtitle}
                </p>
              </div>

              <div className="flex shrink-0 items-center gap-2">
                {viewerRunning ? (
                  <>
                    <Badge variant="emerald" className="h-8 gap-2 px-3 font-mono-num">
                      <span className="h-2 w-2 animate-pulse rounded-full bg-emerald-500" />
                      {viewerStats
                        ? `${viewerStats.backend} · 渲染 ${viewerStats.render_fps} FPS`
                        : "映窗运行中"}
                    </Badge>
                    <Button
                      variant="destructive"
                      onClick={() => void stopLiveViewer()}
                    >
                      <Square className="h-3.5 w-3.5" />
                      停止映窗
                    </Button>
                  </>
                ) : (
                  <>
                    <Button variant="outline" onClick={() => openEditor("edit")}>
                      <SlidersHorizontal className="h-3.5 w-3.5" />
                      编排滤镜链
                    </Button>
                    <Button
                      variant="default"
                      disabled={launching}
                      onClick={() => void handleLaunch()}
                    >
                      {launching ? "启动中…" : launchLabel}
                      <ArrowUpRight className="h-4 w-4" />
                    </Button>
                  </>
                )}

                <Separator orientation="vertical" className="mx-1 h-5" />

                {/* Integrated Frameless Window Controls */}
                <div className="flex items-center gap-0.5">
                  <Button
                    size="icon"
                    variant="ghost"
                    aria-label="最小化窗口"
                    onClick={() => void minimizeWindow()}
                    className="h-7 w-7 text-muted-foreground hover:text-foreground"
                  >
                    <Minus className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    size="icon"
                    variant="ghost"
                    aria-label={isMaximized ? "还原窗口" : "最大化窗口"}
                    onClick={() => void toggleMaximizeWindow().then(setIsMaximized)}
                    className="h-7 w-7 text-muted-foreground hover:text-foreground"
                  >
                    {isMaximized ? (
                      <Copy className="h-3 w-3" />
                    ) : (
                      <Square className="h-3 w-3" />
                    )}
                  </Button>
                  <Button
                    size="icon"
                    variant="ghost"
                    aria-label="关闭窗口"
                    onClick={() => void closeWindow()}
                    className="h-7 w-7 text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
                  >
                    <X className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            </header>

            {/* Scrollable Bento Content */}
            <main className="flex-1 overflow-y-auto p-5">
              <div className="mx-auto flex max-w-5xl flex-col gap-4">
                <SourceStage
                  activeTab={activeTab}
                  caps={caps}
                  windows={windows}
                  selectedWindowId={selectedWindowId}
                  onSelectWindow={setSelectedWindowId}
                  onRefreshWindows={() => void refreshWindows()}
                  refreshingWindows={refreshingWindows}
                  command={command}
                  onCommandChange={setCommand}
                  onBrowseGame={() => void handleBrowseGame()}
                  virtualSize={config.virtual_size}
                  onVirtualSizeChange={(v) => void persistConfig({ ...config, virtual_size: v })}
                  virtualGpu={config.virtual_gpu}
                  onVirtualGpuChange={(v) => void persistConfig({ ...config, virtual_gpu: v })}
                  winePrefix={config.wine_prefix}
                  onWinePrefixChange={(v) => void persistConfig({ ...config, wine_prefix: v })}
                  onBrowseWinePrefix={() => void handleBrowseWinePrefix()}
                  protonPath={config.proton_path}
                  onProtonPathChange={(v) => void persistConfig({ ...config, proton_path: v })}
                  onBrowseProtonPath={() => void handleBrowseProtonPath()}
                  protonRunners={protonRunners}
                  autoSkipLauncher={config.auto_skip_launcher}
                  onAutoSkipLauncherChange={(v) =>
                    void persistConfig({ ...config, auto_skip_launcher: v })
                  }
                  launcherSizeRatio={config.launcher_size_ratio}
                  onLauncherSizeRatioChange={(v) =>
                    void persistConfig({ ...config, launcher_size_ratio: v })
                  }
                  imagePreview={imagePreview}
                  onBrowseImage={() => void handleBrowseImage()}
                  activeSteps={currentProfile.steps}
                  strength={config.amount}
                  targetSize={targetSize}
                  steamId={config.steam_id}
                  steamSizeOverride={steamSizeOverride}
                  onSteamSizeOverrideChange={setSteamSizeChoice}
                  onSteamIdChange={(v) => void persistConfig({ ...config, steam_id: v })}
                  onCopySteamOption={(opt) => {
                    void copyToClipboard(opt);
                    toast.success("已复制 Steam 启动参数", { description: opt });
                  }}
                />

                <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
                  <div className="lg:col-span-7">
                    <PipelineRibbon
                      profile={currentProfile}
                      inputSize={inputSize}
                      targetSize={targetSize}
                      onEditChain={() => openEditor("edit")}
                    />
                  </div>
                  <div className="lg:col-span-5">
                    <ControlDock
                      strength={config.amount}
                      onStrengthChange={(v) => void persistConfig({ ...config, amount: v })}
                      monitors={monitors}
                      selectedMonitor={selectedMonitor}
                      onSelectMonitor={setSelectedMonitor}
                      fpsIndex={config.fps_index}
                      minFps={config.min_fps}
                      onMinimumChange={(v) => void persistConfig({ ...config, min_fps: v })}
                      screenshot={{
                        directory: config.screenshots_dir,
                        template: config.screenshot_template,
                        onSave: (directory, template) => void persistConfig({
                          ...config, screenshots_dir: directory, screenshot_template: template,
                        }),
                      }}
                      onFpsIndexChange={(idx) => void persistConfig({ ...config, fps_index: idx })}
                      fullscreen={config.full}
                      onFullscreenChange={(v) => void persistConfig({ ...config, full: v })}
                      showFpsOverlay={config.show_fps_overlay}
                      onShowFpsOverlayChange={(v) =>
                        void persistConfig({ ...config, show_fps_overlay: v })
                      }
                      fpsOverlayPosition={config.fps_overlay_position}
                      onFpsOverlayPositionChange={(pos) =>
                        void persistConfig({ ...config, fps_overlay_position: pos })
                      }
                    />
                  </div>
                </div>

                {/* Hotkey Reference Footer */}
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/70 bg-muted/20 px-4 py-2 text-[11px] text-muted-foreground">
                  <span>映窗渲染热键</span>
                  <div className="flex flex-wrap items-center gap-3">
                    <Hotkey k="F1" label="帮助" />
                    <Hotkey k="F2" label="分屏对比" />
                    <Hotkey k="F3" label="切换方案" />
                    <Hotkey k="F4/F5" label="强度" />
                    <Hotkey k="Alt+Shift+S / F6" label="截图" />
                    <Hotkey k="F7" label="实时编排" />
                    <Hotkey k="F8" label="状态栏" />
                    <Hotkey k="Shift+F8" label="监控位置" />
                    <Hotkey k="F9" label="直通/缩放" />
                    <Hotkey k="F11" label="全屏" />
                    <Hotkey k="F12" label="返回" />
                  </div>
                </div>
              </div>
            </main>
          </div>

          {editor && (
            <ChainStudioModal
              open={editor.open}
              initialProfile={editor.profile}
              inputSize={editor.inputSize}
              targetSize={editor.targetSize}
              liveMode={editor.mode === "live"}
              onCancel={() => void handleEditorCancel()}
              onSave={(p) => void handleEditorSave(p)}
            />
          )}

          <Toaster theme={darkMode ? "dark" : "light"} />
        </div>
      </TooltipProvider>
    </MotionConfig>
  );
}

function Hotkey({ k, label }: { k: string; label: string }) {
  return (
    <span className="inline-flex items-center gap-1">
      <kbd className="rounded border border-border bg-background px-1.5 py-[1px] font-mono-num text-[10px] text-foreground">
        {k}
      </kbd>
      <span>{label}</span>
    </span>
  );
}
