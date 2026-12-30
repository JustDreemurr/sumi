import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { motion, MotionConfig } from "framer-motion";
import { BrandHeader } from "./components/BrandHeader";
import { ChainStudioModal } from "./components/ChainStudioModal";
import { ControlDock } from "./components/ControlDock";
import { PipelineRibbon } from "./components/PipelineRibbon";
import { SourceStage, type SourceTab } from "./components/SourceStage";
import { ToastViewport, type ToastItem } from "./components/ui/ToastViewport";
import {
  applyLiveProfile,
  copyToClipboard,
  exportProfileToFile,
  getConfig,
  getSystemCapabilities,
  importProfilesFromFile,
  launchViewer,
  listMonitors,
  listWindows,
  pickFile,
  pickSaveFile,
  readImagePreview,
  resumeLiveViewer,
  stopLiveViewer,
  subscribeViewerEvents,
  updateConfig,
} from "./lib/tauri";
import type {
  AppConfig,
  ImagePreviewData,
  MonitorInfo,
  Profile,
  Size2D,
  SystemCapabilities,
  ViewerStatsEvent,
  WindowInfo,
} from "./types/sumi";

interface EditorState {
  open: boolean;
  mode: "edit" | "new" | "duplicate" | "live";
  profileIndex: number;
  profile: Profile;
  inputSize: Size2D;
  targetSize: Size2D;
}

export default function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [caps, setCaps] = useState<SystemCapabilities | null>(null);
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [selectedWindowId, setSelectedWindowId] = useState<number | null>(null);
  const [refreshingWindows, setRefreshingWindows] = useState(false);

  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [selectedMonitor, setSelectedMonitor] = useState(0);

  const [activeTab, setActiveTab] = useState<SourceTab>("window");
  const [command, setCommand] = useState("");
  const [imagePreview, setImagePreview] = useState<ImagePreviewData | null>(null);

  const [launching, setLaunching] = useState(false);
  const [viewerRunning, setViewerRunning] = useState(false);
  const [viewerStats, setViewerStats] = useState<ViewerStatsEvent | null>(null);

  const [editor, setEditor] = useState<EditorState | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastId = useRef(1);

  const pushToast = useCallback(
    (kind: ToastItem["kind"], title: string, detail?: string) => {
      const id = toastId.current++;
      setToasts((prev) => [...prev.slice(-3), { id, kind, title, detail }]);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 4200);
    },
    []
  );

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const persistConfig = useCallback(
    async (next: AppConfig) => {
      setConfig(next);
      try {
        const saved = await updateConfig(next);
        setConfig(saved);
      } catch (e) {
        pushToast("error", "保存配置失败", String(e));
      }
    },
    [pushToast]
  );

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

  // Boot initialization
  useEffect(() => {
    let active = true;
    (async () => {
      const [cfg, sysCaps, mons, wins] = await Promise.all([
        getConfig(),
        getSystemCapabilities(),
        listMonitors(),
        refreshWindows(),
      ]);
      if (!active) return;
      setConfig(cfg);
      setCaps(sysCaps);
      setMonitors(mons);

      if (sysCaps.initial_steam_id) {
        setActiveTab("steam");
        const nextCfg = { ...cfg, steam_id: sysCaps.initial_steam_id };
        setConfig(nextCfg);
      } else if (wins.length === 0) {
        setActiveTab("virtual");
      }
    })();
    return () => {
      active = false;
    };
  }, [refreshWindows]);

  // Subscribe to native OpenGL Viewer events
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
      onStats: (ev) => {
        setViewerStats(ev);
      },
      onError: (msg) => {
        setLaunching(false);
        pushToast("warning", "映窗提示", msg);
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
  }, [pushToast, refreshWindows]);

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
    if (activeTab === "virtual" && config) {
      const parts = config.virtual_size.split("x").map(Number);
      if (parts.length === 2 && parts[0] > 0 && parts[1] > 0) {
        return { width: parts[0], height: parts[1] };
      }
    }
    if (activeTab === "window") {
      const w = windows.find((x) => x.id === selectedWindowId);
      if (w) return { width: w.width, height: w.height };
    }
    return { width: 1280, height: 720 };
  }, [activeTab, imagePreview, config, windows, selectedWindowId]);

  const handleBrowseGame = async () => {
    const path = await pickFile("选择游戏程序");
    if (path) {
      setCommand(`"${path}"`);
    }
  };

  const handleBrowseImage = async () => {
    const path = await pickFile("选择游戏截图", [
      { name: "图片", extensions: ["png", "jpg", "jpeg", "webp", "bmp"] },
    ]);
    if (!path) return;
    try {
      const data = await readImagePreview(path);
      setImagePreview(data);
      pushToast("info", "已载入实时预览", `${data.width}×${data.height} · 可拖动中线对比原图与滤镜`);
    } catch (e) {
      pushToast("error", "无法读取截图", String(e));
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
        pushToast("success", "滤镜链已热更新", updated.name);
      } catch (e) {
        pushToast("error", "热更新失败", String(e));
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
    pushToast("success", "方案已保存", updated.name);
  };

  const handleEditorCancel = async () => {
    const wasLive = editor?.mode === "live";
    setEditor(null);
    if (wasLive) {
      try {
        await resumeLiveViewer();
      } catch {
        // ignore if viewer closed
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
        pushToast(
          res.added > 0 ? "warning" : "error",
          `已导入 ${res.added} 套方案`,
          `已跳过：\n${res.errors.slice(0, 4).join("\n")}`
        );
      } else {
        pushToast("success", `成功导入 ${res.added} 套缩放方案`);
      }
    } catch (e) {
      pushToast("error", "导入失败", String(e));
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
      pushToast("success", "方案已导出", path);
    } catch (e) {
      pushToast("error", "导出失败", String(e));
    }
  };

  const handleDeleteProfile = async () => {
    if (!config) return;
    const removed = currentProfile.name;
    const nextProfiles = config.profiles.filter((_, idx) => idx !== config.selected);
    const nextSelected = Math.min(config.selected, Math.max(0, nextProfiles.length - 1));
    await persistConfig({ ...config, profiles: nextProfiles, selected: nextSelected });
    pushToast("info", "已删除方案", removed);
  };

  const handleLaunch = async () => {
    if (!config) return;
    setLaunching(true);
    try {
      let msg = "";
      if (activeTab === "window") {
        if (!selectedWindowId) {
          throw new Error("请先刷新并选择一个目标游戏窗口");
        }
        msg = await launchViewer({ tab: "window", window_id: selectedWindowId });
      } else if (activeTab === "virtual") {
        msg = await launchViewer({
          tab: "virtual",
          command,
          resolution: config.virtual_size,
          use_gamescope: config.virtual_gpu,
        });
      } else if (activeTab === "image") {
        if (!imagePreview) {
          throw new Error("请先选择一张游戏截图");
        }
        msg = await launchViewer({ tab: "image", path: imagePreview.path });
      } else {
        msg = await launchViewer({ tab: "steam", app_id: config.steam_id });
        setLaunching(false);
        pushToast("info", "Steam 启动请求已发送", msg);
        return;
      }
      if (msg && activeTab === "image") {
        pushToast("success", msg);
      }
    } catch (e) {
      setLaunching(false);
      pushToast("error", "无法启动映窗", e instanceof Error ? e.message : String(e));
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
      <div className="sumi-backdrop flex h-full items-center justify-center">
        <div className="flex items-center gap-3 text-sm text-[#8ee8ca]">
          <span className="h-2.5 w-2.5 animate-pulse rounded-full bg-[#8ee8ca]" />
          正在加载 Sumi · 映窗…
        </div>
      </div>
    );
  }

  return (
    <MotionConfig reducedMotion="user">
      <div className="sumi-backdrop relative flex h-full flex-col overflow-hidden">
        {/* Fine tactile grain layer */}
        <div className="sumi-grain pointer-events-none absolute inset-0 opacity-35" />

        <div className="relative z-10 flex h-full flex-col">
          <BrandHeader
            caps={caps}
            viewerRunning={viewerRunning}
            stats={viewerStats}
            onStopViewer={() => void stopLiveViewer()}
          />

          <motion.main
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.32, ease: [0.22, 1, 0.36, 1] }}
            className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-5 lg:flex-row lg:overflow-hidden"
          >
            {/* Left Workspace Column */}
            <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-4">
              <SourceStage
                activeTab={activeTab}
                onTabChange={setActiveTab}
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
                imagePreview={imagePreview}
                onBrowseImage={() => void handleBrowseImage()}
                activeSteps={currentProfile.steps}
                strength={config.amount}
                targetSize={targetSize}
                steamId={config.steam_id}
                onSteamIdChange={(v) => void persistConfig({ ...config, steam_id: v })}
                onCopySteamOption={() => {
                  const opt = caps?.steam_launch_option ?? "sumi-steam %command%";
                  void copyToClipboard(opt);
                  pushToast("success", "已复制 Steam 启动项", opt);
                }}
              />

              <PipelineRibbon
                profile={currentProfile}
                inputSize={inputSize}
                targetSize={targetSize}
                onEditChain={() => openEditor("edit")}
              />
            </div>

            {/* Right Control Dock */}
            <ControlDock
              profiles={config.profiles}
              selectedIndex={config.selected}
              onSelectProfile={(idx) => void persistConfig({ ...config, selected: idx })}
              onEditProfile={openEditor}
              onImportProfiles={() => void handleImportProfiles()}
              onExportProfile={() => void handleExportProfile()}
              onDeleteProfile={() => void handleDeleteProfile()}
              strength={config.amount}
              onStrengthChange={(v) => void persistConfig({ ...config, amount: v })}
              monitors={monitors}
              selectedMonitor={selectedMonitor}
              onSelectMonitor={setSelectedMonitor}
              fpsIndex={config.fps_index}
              onFpsIndexChange={(idx) => void persistConfig({ ...config, fps_index: idx })}
              fullscreen={config.full}
              onFullscreenChange={(v) => void persistConfig({ ...config, full: v })}
              launching={launching}
              launchLabel={launchLabel}
              onLaunch={() => void handleLaunch()}
            />
          </motion.main>
        </div>

        {/* Chain Editor Modal */}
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

        <ToastViewport toasts={toasts} onDismiss={dismissToast} />
      </div>
    </MotionConfig>
  );
}
