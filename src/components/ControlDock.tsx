import { useState } from "react";
import { motion } from "framer-motion";
import {
  ArrowUpRight,
  CopyPlus,
  Download,
  FilePlus2,
  Maximize2,
  Monitor,
  MoreHorizontal,
  SlidersHorizontal,
  Trash2,
  Upload,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { FPS_OPTIONS, type MonitorInfo, type Profile } from "@/types/sumi";

interface ControlDockProps {
  profiles: Profile[];
  selectedIndex: number;
  onSelectProfile: (idx: number) => void;
  onEditProfile: (mode: "edit" | "new" | "duplicate") => void;
  onImportProfiles: () => void;
  onExportProfile: () => void;
  onDeleteProfile: () => void;

  strength: number;
  onStrengthChange: (v: number) => void;

  monitors: MonitorInfo[];
  selectedMonitor: number;
  onSelectMonitor: (idx: number) => void;

  fpsIndex: number;
  onFpsIndexChange: (idx: number) => void;

  fullscreen: boolean;
  onFullscreenChange: (v: boolean) => void;

  launching: boolean;
  launchLabel: string;
  onLaunch: () => void;
}

const ORDERED_FPS: { idx: number; fps: number }[] = [
  { idx: 2, fps: 15 },
  { idx: 0, fps: 30 },
  { idx: 1, fps: 60 },
  { idx: 3, fps: 90 },
  { idx: 4, fps: 120 },
  { idx: 5, fps: 144 },
  { idx: 6, fps: 160 },
];

export function ControlDock({
  profiles,
  selectedIndex,
  onSelectProfile,
  onEditProfile,
  onImportProfiles,
  onExportProfile,
  onDeleteProfile,
  strength,
  onStrengthChange,
  monitors,
  selectedMonitor,
  onSelectMonitor,
  fpsIndex,
  onFpsIndexChange,
  fullscreen,
  onFullscreenChange,
  launching,
  launchLabel,
  onLaunch,
}: ControlDockProps) {
  const [confirmDelete, setConfirmDelete] = useState(false);

  return (
    <aside className="flex w-full shrink-0 flex-col gap-3.5 lg:w-[356px]">
      {/* Profile & Strength Card */}
      <Card className="p-4">
        <div className="mb-2.5 flex items-center justify-between">
          <span className="text-xs font-medium tracking-wide text-muted-foreground">
            缩放方案
          </span>
          <div className="flex items-center gap-1.5">
            <Button
              size="sm"
              variant="outline"
              onClick={() => onEditProfile("edit")}
              className="h-7 px-2 text-[11.5px]"
            >
              <SlidersHorizontal className="h-3 w-3 text-primary" />
              编辑
            </Button>

            <DropdownMenu onOpenChange={(o) => !o && setConfirmDelete(false)}>
              <DropdownMenuTrigger asChild>
                <Button
                  size="icon"
                  variant="outline"
                  aria-label="管理方案"
                  className="h-7 w-7"
                >
                  <MoreHorizontal className="h-3.5 w-3.5" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onSelect={() => onEditProfile("new")}>
                  <FilePlus2 className="h-3.5 w-3.5 text-primary" />
                  新建空白方案
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => onEditProfile("duplicate")}>
                  <CopyPlus className="h-3.5 w-3.5 text-primary" />
                  复制当前方案
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={onImportProfiles}>
                  <Upload className="h-3.5 w-3.5 text-primary" />
                  导入 Magpie JSON…
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={onExportProfile}>
                  <Download className="h-3.5 w-3.5 text-primary" />
                  导出当前方案…
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                {confirmDelete ? (
                  <DropdownMenuItem
                    onSelect={() => {
                      setConfirmDelete(false);
                      onDeleteProfile();
                    }}
                    className="bg-destructive/22 text-[#ffd0d4] focus:bg-destructive/32 focus:text-[#ffe0e3]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    确认删除此方案？
                  </DropdownMenuItem>
                ) : (
                  <DropdownMenuItem
                    onSelect={(e) => {
                      e.preventDefault();
                      setConfirmDelete(true);
                    }}
                    className="text-[#f49ca3] focus:bg-destructive/15 focus:text-[#ffc2c7]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    删除当前方案
                  </DropdownMenuItem>
                )}
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>

        {/* Radix Select for Profiles */}
        <Select
          value={String(selectedIndex)}
          onValueChange={(v) => onSelectProfile(Number(v))}
        >
          <SelectTrigger aria-label="选择缩放方案" className="h-10 text-[13.5px]">
            <SelectValue placeholder="选择缩放方案" />
          </SelectTrigger>
          <SelectContent>
            {profiles.map((p, idx) => (
              <SelectItem key={`${p.name}-${idx}`} value={String(idx)}>
                <span>{p.name}</span>
                <span className="ml-2 font-mono-num text-[11px] text-muted-foreground">
                  {p.steps.filter((s) => s.enabled).length} 步
                </span>
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        {/* Strength Slider */}
        <div className="mt-4">
          <div className="mb-1.5 flex items-center justify-between text-xs">
            <span className="text-muted-foreground">整体滤镜强度</span>
            <Badge variant="default" className="rounded-md px-2 py-0 font-mono-num">
              {strength}%
            </Badge>
          </div>
          <Slider
            value={[strength]}
            min={0}
            max={100}
            step={1}
            onValueChange={([v]) => onStrengthChange(v)}
            aria-label="整体滤镜强度"
          />
        </div>
      </Card>

      {/* Output & Display Card */}
      <Card className="flex flex-col gap-3.5 p-4">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
            <Monitor className="h-3.5 w-3.5 text-primary" />
            输出显示器
          </span>
          <span className="font-mono-num text-[11px] text-muted-foreground">
            {FPS_OPTIONS[fpsIndex] ?? 120} FPS 目标
          </span>
        </div>

        <Select
          value={String(selectedMonitor)}
          onValueChange={(v) => onSelectMonitor(Number(v))}
        >
          <SelectTrigger aria-label="输出显示器" className="font-mono-num text-xs">
            <SelectValue placeholder="选择显示器" />
          </SelectTrigger>
          <SelectContent>
            {monitors.map((m) => (
              <SelectItem key={m.index} value={String(m.index)} className="font-mono-num text-xs">
                {m.name} · {m.width} × {m.height}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        <div>
          <div className="mb-1.5 text-[11.5px] text-muted-foreground">采集与渲染帧率上限</div>
          <div className="grid grid-cols-7 gap-1 rounded-xl border border-white/[0.06] bg-[#0d121a] p-1">
            {ORDERED_FPS.map(({ idx, fps }) => {
              const active = fpsIndex === idx;
              return (
                <button
                  key={fps}
                  type="button"
                  onClick={() => onFpsIndexChange(idx)}
                  className={`relative z-10 rounded-lg py-1.5 font-mono-num text-[11px] font-medium transition-colors cursor-pointer ${
                    active
                      ? "font-semibold text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {active && (
                    <motion.span
                      layoutId="shadcn-fps-active-pill"
                      transition={{ type: "spring", stiffness: 520, damping: 34 }}
                      className="absolute inset-0 -z-10 rounded-lg bg-primary shadow-[0_2px_10px_rgba(142,232,202,0.45)]"
                    />
                  )}
                  {fps}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex items-center justify-between rounded-xl border border-border/75 bg-[#0e141d]/85 px-3 py-2.5">
          <span className="flex items-center gap-2 text-xs font-medium text-foreground/90">
            <Maximize2 className="h-3.5 w-3.5 text-primary" />
            启动时全屏显示
          </span>
          <Switch
            checked={fullscreen}
            onCheckedChange={onFullscreenChange}
            aria-label="启动时全屏显示"
          />
        </div>
      </Card>

      {/* Primary Launch Action */}
      <Button
        variant="default"
        size="lg"
        disabled={launching}
        onClick={onLaunch}
        className="group w-full tracking-wide"
      >
        <span>{launching ? "正在启动映窗…" : launchLabel}</span>
        <ArrowUpRight className="h-4.5 w-4.5 transition-transform duration-200 group-hover:translate-x-0.5 group-hover:-translate-y-0.5" />
      </Button>

      <div className="flex flex-wrap items-center justify-center gap-x-3 gap-y-1.5 px-1 text-[11px] text-muted-foreground">
        <Hotkey k="F2" label="分屏对比" />
        <Hotkey k="F3" label="切方案" />
        <Hotkey k="F7" label="实时编排" />
        <Hotkey k="F8" label="帧率" />
        <Hotkey k="F11" label="全屏" />
        <Hotkey k="F12" label="返回" />
      </div>
    </aside>
  );
}

function Hotkey({ k, label }: { k: string; label: string }) {
  return (
    <span className="inline-flex items-center gap-1">
      <kbd className="rounded border border-border bg-secondary/70 px-1.5 py-[1px] font-mono-num text-[10px] text-foreground/80">
        {k}
      </kbd>
      <span>{label}</span>
    </span>
  );
}
