import { useState } from "react";
import { motion } from "framer-motion";
import {
  AppWindow,
  Check,
  CopyPlus,
  Download,
  FilePlus2,
  Gamepad2,
  Image as ImageIcon,
  MonitorPlay,
  Moon,
  MoreHorizontal,
  Plus,
  Sun,
  Trash2,
  Upload,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Separator } from "@/components/ui/separator";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { startWindowDragging } from "@/lib/tauri";
import type { SourceTab } from "@/components/SourceStage";
import type { Profile, SystemCapabilities } from "@/types/sumi";

interface AppSidebarProps {
  activeTab: SourceTab;
  onTabChange: (tab: SourceTab) => void;
  windowCount: number;

  profiles: Profile[];
  selectedIndex: number;
  onSelectProfile: (idx: number) => void;
  onEditProfile: (mode: "edit" | "new" | "duplicate") => void;
  onImportProfiles: () => void;
  onExportProfile: () => void;
  onDeleteProfile: () => void;

  caps: SystemCapabilities | null;
  darkMode: boolean;
  onToggleTheme: () => void;
}

const NAV_ITEMS: { id: SourceTab; label: string; icon: typeof AppWindow }[] = [
  { id: "window", label: "已有窗口", icon: AppWindow },
  { id: "virtual", label: "独立启动", icon: MonitorPlay },
  { id: "image", label: "截图预览", icon: ImageIcon },
  { id: "steam", label: "Steam 游戏", icon: Gamepad2 },
];

export function AppSidebar({
  activeTab,
  onTabChange,
  windowCount,
  profiles,
  selectedIndex,
  onSelectProfile,
  onEditProfile,
  onImportProfiles,
  onExportProfile,
  onDeleteProfile,
  caps,
  darkMode,
  onToggleTheme,
}: AppSidebarProps) {
  const [confirmDelete, setConfirmDelete] = useState(false);

  return (
    <aside className="flex h-full w-[238px] shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground">
      {/* Brand Header (Draggable Titlebar Region) */}
      <div
        data-tauri-drag-region
        onMouseDown={(e) => {
          if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
          void startWindowDragging();
        }}
        className="flex h-14 items-center justify-between border-b border-sidebar-border px-4"
      >
        <div data-tauri-drag-region className="flex items-center gap-2.5">
          <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-xs">
            <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none">
              <circle cx="12" cy="12" r="8.5" stroke="currentColor" strokeWidth="2" />
              <line
                x1="7.5"
                y1="16.5"
                x2="16.5"
                y2="7.5"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
              />
            </svg>
          </div>
          <div className="leading-none">
            <div className="flex items-center gap-1.5">
              <span className="text-sm font-semibold tracking-tight">Sumi</span>
              <span className="text-xs font-medium text-muted-foreground">映窗</span>
            </div>
            <span className="font-mono-num text-[10px] text-muted-foreground">
              v2.0 · shadcn/ui
            </span>
          </div>
        </div>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              onClick={onToggleTheme}
              aria-label="切换明暗主题"
              className="h-7 w-7"
            >
              {darkMode ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
            </Button>
          </TooltipTrigger>
          <TooltipContent side="right">
            {darkMode ? "切换浅色主题" : "切换深色主题"}
          </TooltipContent>
        </Tooltip>
      </div>

      {/* Scrollable Navigation & Profiles */}
      <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-3 py-4">
        {/* Source Navigation */}
        <div>
          <div className="mb-1.5 px-2 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
            画面来源
          </div>
          <nav className="flex flex-col gap-0.5" aria-label="画面来源">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onTabChange(item.id)}
                  className={`relative flex w-full items-center justify-between rounded-md px-2.5 py-2 text-[13px] font-medium transition-colors cursor-pointer ${
                    active
                      ? "text-foreground"
                      : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
                  }`}
                >
                  {active && (
                    <motion.span
                      layoutId="sidebar-source-active"
                      transition={{ type: "spring", stiffness: 520, damping: 36 }}
                      className="absolute inset-0 -z-0 rounded-md bg-accent"
                    />
                  )}
                  <span className="relative z-10 flex items-center gap-2.5">
                    <Icon className="h-4 w-4" />
                    {item.label}
                  </span>
                  {item.id === "window" && (
                    <Badge
                      variant={active ? "outline" : "secondary"}
                      className="relative z-10 h-5 px-1.5 font-mono-num text-[10px]"
                    >
                      {windowCount}
                    </Badge>
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        <Separator />

        {/* Quick Profile Switcher */}
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="mb-1.5 flex items-center justify-between px-2">
            <span className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
              缩放方案
            </span>
            <div className="flex items-center gap-0.5">
              <Tooltip>
                <TooltipTrigger asChild>
                  <Button
                    size="icon"
                    variant="ghost"
                    onClick={() => onEditProfile("new")}
                    aria-label="新建空白方案"
                    className="h-6 w-6"
                  >
                    <Plus className="h-3.5 w-3.5" />
                  </Button>
                </TooltipTrigger>
                <TooltipContent>新建空白方案</TooltipContent>
              </Tooltip>

              <DropdownMenu onOpenChange={(o) => !o && setConfirmDelete(false)}>
                <DropdownMenuTrigger asChild>
                  <Button
                    size="icon"
                    variant="ghost"
                    aria-label="管理方案"
                    className="h-6 w-6"
                  >
                    <MoreHorizontal className="h-3.5 w-3.5" />
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuItem onSelect={() => onEditProfile("new")}>
                    <FilePlus2 className="h-3.5 w-3.5" />
                    新建空白方案
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={() => onEditProfile("duplicate")}>
                    <CopyPlus className="h-3.5 w-3.5" />
                    复制当前方案
                  </DropdownMenuItem>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem onSelect={onImportProfiles}>
                    <Upload className="h-3.5 w-3.5" />
                    导入 Magpie JSON…
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={onExportProfile}>
                    <Download className="h-3.5 w-3.5" />
                    导出当前方案…
                  </DropdownMenuItem>
                  <DropdownMenuSeparator />
                  {confirmDelete ? (
                    <DropdownMenuItem
                      onSelect={() => {
                        setConfirmDelete(false);
                        onDeleteProfile();
                      }}
                      className="bg-destructive/15 text-destructive focus:bg-destructive/25 focus:text-destructive"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      确认删除当前方案？
                    </DropdownMenuItem>
                  ) : (
                    <DropdownMenuItem
                      onSelect={(e) => {
                        e.preventDefault();
                        setConfirmDelete(true);
                      }}
                      className="text-destructive focus:bg-destructive/15 focus:text-destructive"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      删除当前方案
                    </DropdownMenuItem>
                  )}
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
          </div>

          <div className="flex flex-col gap-0.5 overflow-y-auto pr-0.5">
            {profiles.map((p, idx) => {
              const active = idx === selectedIndex;
              const stepCount = p.steps.filter((s) => s.enabled).length;
              return (
                <button
                  key={`${p.name}-${idx}`}
                  type="button"
                  onClick={() => onSelectProfile(idx)}
                  className={`group flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left text-xs transition-colors cursor-pointer ${
                    active
                      ? "bg-accent font-medium text-foreground"
                      : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
                  }`}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <Check
                      className={`h-3.5 w-3.5 shrink-0 transition-opacity ${
                        active ? "opacity-100 text-foreground" : "opacity-0"
                      }`}
                    />
                    <span className="truncate">{p.name}</span>
                  </span>
                  <span className="shrink-0 font-mono-num text-[10px] text-muted-foreground">
                    {stepCount}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Environment Status Footer */}
      {caps && (
        <div className="border-t border-sidebar-border px-3.5 py-3">
          <div className="flex flex-wrap items-center gap-1.5">
            <StatusDot
              ok={caps.has_gamescope}
              label={caps.has_gamescope ? "Gamescope" : "Xvfb"}
            />
            <StatusDot
              ok={caps.has_x11}
              label={
                caps.has_wayland
                  ? caps.has_x11
                    ? "XWayland"
                    : "Wayland"
                  : caps.has_x11
                    ? "X11"
                    : "无显示"
              }
            />
            <StatusDot ok label="GL 3.3" />
          </div>
        </div>
      )}
    </aside>
  );
}

function StatusDot({ ok, label }: { ok: boolean; label: string }) {
  return (
    <span className="inline-flex items-center gap-1.5 rounded-md border border-border bg-background/70 px-2 py-0.5 text-[10.5px] text-muted-foreground">
      <span
        className={`h-1.5 w-1.5 rounded-full ${
          ok ? "bg-emerald-500" : "bg-muted-foreground/40"
        }`}
      />
      {label}
    </span>
  );
}
