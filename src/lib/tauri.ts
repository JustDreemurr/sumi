import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import type {
  AppConfig,
  ImagePreviewData,
  ImportResult,
  MonitorInfo,
  OpenEditorEvent,
  Profile,
  SystemCapabilities,
  ViewerStatsEvent,
  WindowInfo,
  WireShaderPass,
} from "../types/sumi";
import { createStep } from "../types/sumi";

export const isTauriEnv = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const fallbackConfig: AppConfig = {
  profiles: [
    {
      name: "视觉小说 · 清晰",
      steps: [createStep(0), { ...createStep(4), params: { sharpness: 0.2 } }],
    },
    {
      name: "压缩画面 · 降噪",
      steps: [createStep(1), { ...createStep(4), params: { sharpness: 0.2 } }],
    },
    {
      name: "柔和修复",
      steps: [createStep(3), createStep(0), createStep(8)],
    },
    {
      name: "双三次 · Catmull-Rom",
      steps: [{ ...createStep(5), params: { paramB: 0, paramC: 0.5 } }],
    },
    { name: "像素 · 整数倍", steps: [createStep(6)] },
    { name: "双线性", steps: [createStep(7)] },
  ],
  selected: 0,
  amount: 100,
  fps_index: 7,
  min_fps: 10,
  screenshots_dir: "",
  screenshot_template: "%PN:20%",
  full: true,
  virtual_size: "1920x1080",
  virtual_gpu: true,
  wine_prefix: "",
  proton_path: "",
  steam_id: "412830",
  auto_skip_launcher: true,
  launcher_size_ratio: 80,
  show_fps_overlay: true,
  fps_overlay_position: "top-right",
  display_migration: true,
};

export async function getConfig(): Promise<AppConfig> {
  if (!isTauriEnv()) return structuredClone(fallbackConfig);
  return invoke<AppConfig>("get_config");
}

export async function updateConfig(config: AppConfig): Promise<AppConfig> {
  if (!isTauriEnv()) return config;
  return invoke<AppConfig>("update_config", { config });
}

export async function getSystemCapabilities(): Promise<SystemCapabilities> {
  if (!isTauriEnv()) {
    return {
      has_x11: true,
      has_wayland: true,
      has_gamescope: true,
      has_xvfb: true,
      has_wine: true,
      has_steam: true,
      sumi_steam_path: "/usr/bin/sumi-steam",
      steam_launch_option: "sumi-steam %command%",
      config_path: "~/.config/Sumi/config.json",
      initial_steam_id: null,
    };
  }
  return invoke<SystemCapabilities>("get_system_capabilities");
}

export async function listProtonRunners(): Promise<string[]> {
  if (!isTauriEnv()) return [];
  return invoke<string[]>("list_proton_runners");
}

export async function listWindows(): Promise<WindowInfo[]> {
  if (!isTauriEnv()) {
    return [
      { id: 0x1a00001, title: "STEINS;GATE (Preview Mock)", width: 1280, height: 720 },
      { id: 0x1a00002, title: "CLANNAD (Preview Mock)", width: 1280, height: 720 },
    ];
  }
  return invoke<WindowInfo[]>("list_windows");
}

export async function listMonitors(): Promise<MonitorInfo[]> {
  if (!isTauriEnv()) {
    return [{ index: 0, name: "DP-1", width: 2560, height: 1440, scale_factor: 1.0 }];
  }
  return invoke<MonitorInfo[]>("list_monitors");
}

export async function readImagePreview(path: string): Promise<ImagePreviewData> {
  return invoke<ImagePreviewData>("read_image_preview", { path });
}

const effectGraphCache = new Map<number, WireShaderPass[]>();

export async function getEffectGraph(kind: number): Promise<WireShaderPass[]> {
  const cached = effectGraphCache.get(kind);
  if (cached) return cached;
  if (!isTauriEnv()) {
    return [
      {
        id: "browser_passthrough",
        inputs: [{ kind: "input" }],
        outputs: [],
        size: "output",
        glsl: "void main() { u_o0 = vec4(texture(u_t0, uv).rgb, 1.0); }\n",
      },
    ];
  }
  const graph = await invoke<WireShaderPass[]>("get_effect_graph", { kind });
  effectGraphCache.set(kind, graph);
  return graph;
}

export async function importProfilesFromFile(path: string): Promise<ImportResult> {
  return invoke<ImportResult>("import_profiles_from_file", { path });
}

export async function exportProfileToFile(index: number, path: string): Promise<void> {
  return invoke<void>("export_profile_to_file", { index, path });
}

export type LaunchPayload =
  | { tab: "window"; window_id: number }
  | {
      tab: "virtual";
      command: string;
      resolution: string;
      use_gamescope: boolean;
      wine_prefix: string;
      proton_path: string;
    }
  | { tab: "image"; path: string }
  | { tab: "steam"; app_id: string };

export async function launchViewer(request: LaunchPayload): Promise<string> {
  if (!isTauriEnv()) return "浏览器预览模式无法启动原生窗口";
  return invoke<string>("launch_viewer", { request });
}

export async function applyLiveProfile(index: number, profile: Profile): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("apply_live_profile", { index, profile });
}

export async function resumeLiveViewer(): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("resume_live_viewer");
}

export async function stopLiveViewer(): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("stop_live_viewer");
}

export async function pickDirectory(title: string): Promise<string | null> {
  if (!isTauriEnv()) return null;
  const res = await open({ title, directory: true, multiple: false });
  return typeof res === "string" ? res : null;
}

export async function pickFile(
  title: string,
  filters?: { name: string; extensions: string[] }[]
): Promise<string | null> {
  if (!isTauriEnv()) return null;
  const res = await open({ title, multiple: false, filters });
  return typeof res === "string" ? res : null;
}

export async function pickSaveFile(
  title: string,
  defaultPath: string,
  filters?: { name: string; extensions: string[] }[]
): Promise<string | null> {
  if (!isTauriEnv()) return null;
  return save({ title, defaultPath, filters });
}

export async function copyToClipboard(text: string): Promise<void> {
  if (isTauriEnv()) {
    await writeText(text);
  } else if (navigator.clipboard) {
    await navigator.clipboard.writeText(text);
  }
}

export async function startWindowDragging(): Promise<void> {
  if (!isTauriEnv()) return;
  await getCurrentWindow().startDragging();
}

export async function minimizeWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  await getCurrentWindow().minimize();
}

export async function toggleMaximizeWindow(): Promise<boolean> {
  if (!isTauriEnv()) return false;
  const win = getCurrentWindow();
  await win.toggleMaximize();
  return win.isMaximized();
}

export async function isWindowMaximized(): Promise<boolean> {
  if (!isTauriEnv()) return false;
  return getCurrentWindow().isMaximized();
}

export async function closeWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  await getCurrentWindow().close();
}

export async function subscribeWindowMaximized(
  onChange: (maximized: boolean) => void
): Promise<UnlistenFn | null> {
  if (!isTauriEnv()) return null;
  const win = getCurrentWindow();
  onChange(await win.isMaximized());
  return win.onResized(async () => {
    onChange(await win.isMaximized());
  });
}

export async function subscribeViewerEvents(handlers: {
  onStarted?: () => void;
  onOpenEditor?: (ev: OpenEditorEvent) => void;
  onStats?: (ev: ViewerStatsEvent) => void;
  onError?: (message: string) => void;
  onClosed?: (ev: { selected: number; strength: number }) => void;
  onExited?: () => void;
}): Promise<UnlistenFn[]> {
  if (!isTauriEnv()) return [];
  const unlisteners: UnlistenFn[] = [];
  if (handlers.onStarted) {
    unlisteners.push(await listen("viewer-started", () => handlers.onStarted?.()));
  }
  if (handlers.onOpenEditor) {
    unlisteners.push(
      await listen<OpenEditorEvent>("viewer-open-editor", (e) =>
        handlers.onOpenEditor?.(e.payload)
      )
    );
  }
  if (handlers.onStats) {
    unlisteners.push(
      await listen<ViewerStatsEvent>("viewer-stats", (e) => handlers.onStats?.(e.payload))
    );
  }
  if (handlers.onError) {
    unlisteners.push(
      await listen<{ message: string }>("viewer-error", (e) =>
        handlers.onError?.(e.payload.message)
      )
    );
  }
  if (handlers.onClosed) {
    unlisteners.push(
      await listen<{ selected: number; strength: number }>("viewer-closed", (e) =>
        handlers.onClosed?.(e.payload)
      )
    );
  }
  if (handlers.onExited) {
    unlisteners.push(await listen("viewer-exited", () => handlers.onExited?.()));
  }
  return unlisteners;
}
