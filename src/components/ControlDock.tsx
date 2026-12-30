import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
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
import { FPS_OPTIONS, type MonitorInfo, type Profile } from "../types/sumi";
import { Button } from "./ui/Button";
import { Select } from "./ui/Select";
import { Slider } from "./ui/Slider";
import { Switch } from "./ui/Switch";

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
  const [menuOpen, setMenuOpen] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  return (
    <aside className="flex w-full shrink-0 flex-col gap-3.5 lg:w-[356px]">
      {/* Profile & Strength Card */}
      <div className="sumi-glass relative rounded-2xl p-4">
        <div className="mb-2.5 flex items-center justify-between">
          <span className="text-xs font-medium tracking-wide text-[#9bb0c4]">
            缩放方案
          </span>
          <div className="relative flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => onEditProfile("edit")}
              className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-[#1a2230] px-2 py-1 text-[11.5px] font-medium text-[#d4e3f0] transition-colors hover:border-[#8ee8ca]/35 hover:text-[#b7fce3] cursor-pointer"
            >
              <SlidersHorizontal className="h-3 w-3 text-[#8ee8ca]" />
              编辑
            </button>
            <button
              type="button"
              onClick={() => {
                setMenuOpen((o) => !o);
                setConfirmDelete(false);
              }}
              aria-label="管理方案"
              className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-white/10 bg-[#1a2230] text-[#b7c7d8] transition-colors hover:border-[#8ee8ca]/35 hover:text-[#e6fff6] cursor-pointer"
            >
              <MoreHorizontal className="h-3.5 w-3.5" />
            </button>

            {/* Animated Popover Menu */}
            <AnimatePresence>
              {menuOpen && (
                <>
                  <div
                    className="fixed inset-0 z-20"
                    onClick={() => {
                      setMenuOpen(false);
                      setConfirmDelete(false);
                    }}
                  />
                  <motion.div
                    initial={{ opacity: 0, y: -6, scale: 0.96 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    exit={{ opacity: 0, y: -4, scale: 0.96 }}
                    transition={{ type: "spring", stiffness: 520, damping: 32 }}
                    className="absolute top-9 right-0 z-30 w-48 overflow-hidden rounded-xl border border-[#8ee8ca]/22 bg-[#141c28]/96 p-1.5 shadow-[0_18px_40px_-8px_rgba(0,0,0,0.75)] backdrop-blur-lg"
                  >
                    <MenuItem
                      icon={FilePlus2}
                      label="新建空白方案"
                      onClick={() => {
                        setMenuOpen(false);
                        onEditProfile("new");
                      }}
                    />
                    <MenuItem
                      icon={CopyPlus}
                      label="复制当前方案"
                      onClick={() => {
                        setMenuOpen(false);
                        onEditProfile("duplicate");
                      }}
                    />
                    <div className="my-1 h-px bg-white/[0.07]" />
                    <MenuItem
                      icon={Upload}
                      label="导入 Magpie JSON…"
                      onClick={() => {
                        setMenuOpen(false);
                        onImportProfiles();
                      }}
                    />
                    <MenuItem
                      icon={Download}
                      label="导出当前方案…"
                      onClick={() => {
                        setMenuOpen(false);
                        onExportProfile();
                      }}
                    />
                    <div className="my-1 h-px bg-white/[0.07]" />
                    {confirmDelete ? (
                      <button
                        type="button"
                        onClick={() => {
                          setConfirmDelete(false);
                          setMenuOpen(false);
                          onDeleteProfile();
                        }}
                        className="flex w-full items-center gap-2 rounded-lg bg-[#f07d87]/22 px-2.5 py-2 text-xs font-medium text-[#ffc7cc] transition-colors hover:bg-[#f07d87]/32 cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        确认删除此方案？
                      </button>
                    ) : (
                      <button
                        type="button"
                        onClick={() => setConfirmDelete(true)}
                        className="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs text-[#f09098] transition-colors hover:bg-[#f07d87]/14 cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        删除当前方案
                      </button>
                    )}
                  </motion.div>
                </>
              )}
            </AnimatePresence>
          </div>
        </div>

        {/* Profile Selector */}
        <Select
          ariaLabel="选择缩放方案"
          triggerClassName="h-10 text-[13.5px]"
          value={selectedIndex}
          onChange={(v) => onSelectProfile(Number(v))}
          options={profiles.map((p, idx) => ({
            value: idx,
            label: p.name,
            hint: `${p.steps.filter((s) => s.enabled).length} 步`,
          }))}
        />

        {/* Strength Slider */}
        <div className="mt-4">
          <div className="mb-1.5 flex items-center justify-between text-xs">
            <span className="text-[#9bb0c4]">整体滤镜强度</span>
            <span className="rounded-md bg-[#8ee8ca]/12 px-2 py-0.5 font-mono-num text-xs font-semibold text-[#a8f5db]">
              {strength}%
            </span>
          </div>
          <Slider
            value={strength}
            min={0}
            max={100}
            step={1}
            onChange={onStrengthChange}
            ariaLabel="整体滤镜强度"
          />
        </div>
      </div>

      {/* Output & Display Card */}
      <div className="sumi-glass flex flex-col gap-3.5 rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 text-xs font-medium text-[#9bb0c4]">
            <Monitor className="h-3.5 w-3.5 text-[#8ee8ca]" />
            输出显示器
          </span>
          <span className="font-mono-num text-[11px] text-[#788ca2]">
            {FPS_OPTIONS[fpsIndex] ?? 120} FPS 目标
          </span>
        </div>

        <Select
          ariaLabel="输出显示器"
          triggerClassName="font-mono-num text-xs"
          value={selectedMonitor}
          onChange={(v) => onSelectMonitor(Number(v))}
          options={monitors.map((m) => ({
            value: m.index,
            label: `${m.name} · ${m.width} × ${m.height}`,
          }))}
        />

        {/* Spring FPS Selector */}
        <div>
          <div className="mb-1.5 text-[11.5px] text-[#8396ac]">采集与渲染帧率上限</div>
          <div className="grid grid-cols-7 gap-1 rounded-xl border border-white/[0.06] bg-[#0e131b] p-1">
            {ORDERED_FPS.map(({ idx, fps }) => {
              const active = fpsIndex === idx;
              return (
                <button
                  key={fps}
                  type="button"
                  onClick={() => onFpsIndexChange(idx)}
                  className={`relative z-10 rounded-lg py-1.5 font-mono-num text-[11px] font-medium transition-colors cursor-pointer ${
                    active ? "text-[#0b231b] font-semibold" : "text-[#8396ac] hover:text-[#d5e2ee]"
                  }`}
                >
                  {active && (
                    <motion.span
                      layoutId="fps-active-pill"
                      transition={{ type: "spring", stiffness: 520, damping: 34 }}
                      className="absolute inset-0 -z-10 rounded-lg bg-[#8ee8ca] shadow-[0_2px_10px_rgba(142,232,202,0.45)]"
                    />
                  )}
                  {fps}
                </button>
              );
            })}
          </div>
        </div>

        {/* Fullscreen Switch */}
        <div className="flex items-center justify-between rounded-xl border border-white/[0.06] bg-[#101620]/80 px-3 py-2.5">
          <span className="flex items-center gap-2 text-xs font-medium text-[#d3e0ec]">
            <Maximize2 className="h-3.5 w-3.5 text-[#8ee8ca]" />
            启动时全屏显示
          </span>
          <Switch
            size="sm"
            checked={fullscreen}
            onChange={onFullscreenChange}
            ariaLabel="启动时全屏显示"
          />
        </div>
      </div>

      {/* Primary Launch Action */}
      <Button
        variant="primary"
        size="lg"
        disabled={launching}
        onClick={onLaunch}
        className="group w-full text-[15px] tracking-wide"
      >
        <span>{launching ? "正在启动映窗…" : launchLabel}</span>
        <ArrowUpRight className="h-4.5 w-4.5 transition-transform duration-200 group-hover:translate-x-0.5 group-hover:-translate-y-0.5" />
      </Button>

      {/* Subtle Hotkey Strip */}
      <div className="flex flex-wrap items-center justify-center gap-x-3 gap-y-1.5 px-1 text-[11px] text-[#75889e]">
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

function MenuItem({
  icon: Icon,
  label,
  onClick,
}: {
  icon: typeof FilePlus2;
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs text-[#d6e4f0] transition-colors hover:bg-white/[0.07] hover:text-[#c0fde8] cursor-pointer"
    >
      <Icon className="h-3.5 w-3.5 text-[#8ee8ca]" />
      {label}
    </button>
  );
}

function Hotkey({ k, label }: { k: string; label: string }) {
  return (
    <span className="inline-flex items-center gap-1">
      <kbd className="rounded border border-white/12 bg-white/[0.04] px-1.5 py-[1px] font-mono-num text-[10px] text-[#a7bad0]">
        {k}
      </kbd>
      <span>{label}</span>
    </span>
  );
}
