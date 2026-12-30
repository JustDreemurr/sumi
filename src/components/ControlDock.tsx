import { motion } from "framer-motion";
import { Activity, Maximize2, Monitor } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { FPS_OPTIONS, type MonitorInfo } from "@/types/sumi";

interface ControlDockProps {
  strength: number;
  onStrengthChange: (v: number) => void;

  monitors: MonitorInfo[];
  selectedMonitor: number;
  onSelectMonitor: (idx: number) => void;

  fpsIndex: number;
  onFpsIndexChange: (idx: number) => void;

  fullscreen: boolean;
  onFullscreenChange: (v: boolean) => void;

  showFpsOverlay: boolean;
  onShowFpsOverlayChange: (v: boolean) => void;

  fpsOverlayPosition: "top-left" | "top-right" | "bottom-left" | "bottom-right";
  onFpsOverlayPositionChange: (
    v: "top-left" | "top-right" | "bottom-left" | "bottom-right"
  ) => void;
}

const HUD_CORNERS: {
  id: "top-left" | "top-right" | "bottom-left" | "bottom-right";
  label: string;
}[] = [
  { id: "top-left", label: "左上" },
  { id: "top-right", label: "右上" },
  { id: "bottom-left", label: "左下" },
  { id: "bottom-right", label: "右下" },
];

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
  strength,
  onStrengthChange,
  monitors,
  selectedMonitor,
  onSelectMonitor,
  fpsIndex,
  onFpsIndexChange,
  fullscreen,
  onFullscreenChange,
  showFpsOverlay,
  onShowFpsOverlayChange,
  fpsOverlayPosition,
  onFpsOverlayPositionChange,
}: ControlDockProps) {
  return (
    <Card className="flex flex-col">
      <CardHeader className="flex-row items-center justify-between space-y-0">
        <div>
          <CardTitle>渲染与输出</CardTitle>
          <CardDescription>强度混合、目标显示器与帧率上限</CardDescription>
        </div>
        <Badge variant="outline" className="font-mono-num">
          {FPS_OPTIONS[fpsIndex] ?? 120} FPS
        </Badge>
      </CardHeader>

      <CardContent className="space-y-4">
        {/* Strength Slider */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between">
            <Label>整体滤镜强度</Label>
            <span className="font-mono-num text-xs font-semibold">{strength}%</span>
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

        {/* Display Selector */}
        <div className="space-y-1.5">
          <Label className="flex items-center gap-1.5">
            <Monitor className="h-3.5 w-3.5" />
            输出显示器
          </Label>
          <Select
            value={String(selectedMonitor)}
            onValueChange={(v) => onSelectMonitor(Number(v))}
          >
            <SelectTrigger aria-label="输出显示器" className="font-mono-num text-xs">
              <SelectValue placeholder="选择显示器" />
            </SelectTrigger>
            <SelectContent>
              {monitors.map((m) => (
                <SelectItem
                  key={m.index}
                  value={String(m.index)}
                  className="font-mono-num text-xs"
                >
                  {m.name} · {m.width} × {m.height}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>

        {/* Segmented FPS Selector */}
        <div className="space-y-1.5">
          <Label>采集与渲染帧率上限</Label>
          <div className="grid grid-cols-7 gap-1 rounded-lg border border-border bg-muted/40 p-1">
            {ORDERED_FPS.map(({ idx, fps }) => {
              const active = fpsIndex === idx;
              return (
                <button
                  key={fps}
                  type="button"
                  onClick={() => onFpsIndexChange(idx)}
                  className={`relative z-10 rounded-md py-1 font-mono-num text-[11px] font-medium transition-colors cursor-pointer ${
                    active
                      ? "font-semibold text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {active && (
                    <motion.span
                      layoutId="shadcn-fps-pill"
                      transition={{ type: "spring", stiffness: 540, damping: 36 }}
                      className="absolute inset-0 -z-10 rounded-md bg-primary shadow-xs"
                    />
                  )}
                  {fps}
                </button>
              );
            })}
          </div>
        </div>

        {/* Fullscreen Switch */}
        <div className="flex items-center justify-between rounded-lg border border-border bg-muted/25 px-3 py-2">
          <span className="flex items-center gap-2 text-xs font-medium">
            <Maximize2 className="h-3.5 w-3.5 text-muted-foreground" />
            启动时全屏显示
          </span>
          <Switch
            checked={fullscreen}
            onCheckedChange={onFullscreenChange}
            aria-label="启动时全屏显示"
          />
        </div>

        {/* Real-time FPS Overlay Monitor */}
        <div className="space-y-2 rounded-lg border border-border bg-muted/25 px-3 py-2.5">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-2 text-xs font-medium">
              <Activity className="h-3.5 w-3.5 text-emerald-500" />
              游戏内帧率监控叠加层
            </span>
            <Switch
              checked={showFpsOverlay}
              onCheckedChange={onShowFpsOverlayChange}
              aria-label="启用游戏内帧率监控叠加层"
            />
          </div>
          {showFpsOverlay && (
            <div className="flex items-center justify-between gap-2 border-t border-border/60 pt-2">
              <span className="text-[11px] text-muted-foreground">叠加位置（Shift+F8 切角）</span>
              <div className="flex items-center gap-1">
                {HUD_CORNERS.map((c) => (
                  <Button
                    key={c.id}
                    size="sm"
                    variant={fpsOverlayPosition === c.id ? "default" : "outline"}
                    onClick={() => onFpsOverlayPositionChange(c.id)}
                    className="h-6 px-2 text-[11px]"
                  >
                    {c.label}
                  </Button>
                ))}
              </div>
            </div>
          )}
        </div>
      </CardContent>
    </Card>
  );
}
