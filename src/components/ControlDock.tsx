import { ScreenshotSettings, type ScreenshotOptions } from "./ScreenshotSettings";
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
  minFps: number;
  onMinimumChange: (fps: number) => void;
  screenshot: ScreenshotOptions;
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

// Sort for presentation only. Persisted indices are shared with the CLI.
const ORDERED_FPS = FPS_OPTIONS.map((fps, idx) => ({ fps, idx })).sort((a, b) => a.fps - b.fps);

export function ControlDock({
  strength,
  onStrengthChange,
  monitors,
  selectedMonitor,
  onSelectMonitor,
  fpsIndex,
  minFps,
  onMinimumChange,
  screenshot,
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
          <CardDescription>滤镜强度、显示器与动态帧率</CardDescription>
        </div>
        <Badge variant="outline" className="font-mono-num">
          {FPS_OPTIONS[fpsIndex] ? `上限 ${FPS_OPTIONS[fpsIndex]} FPS` : "跟随刷新率"}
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

        <div className="space-y-2">
          <div className="grid grid-cols-2 gap-3">
            <div className="min-w-0 space-y-1.5">
              <Label htmlFor="min-fps">最低帧率</Label>
              <Select value={String(minFps)} onValueChange={(v) => onMinimumChange(Number(v))}>
                <SelectTrigger id="min-fps" className="tabular-nums">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {[0, 1, 5, 10, 15].map((fps) => (
                    <SelectItem key={fps} value={String(fps)}>
                      {fps ? `${fps} FPS` : "仅新帧"}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="min-w-0 space-y-1.5">
              <Label htmlFor="max-fps">帧率上限</Label>
              <Select value={String(fpsIndex)} onValueChange={(v) => onFpsIndexChange(Number(v))}>
                <SelectTrigger id="max-fps" className="tabular-nums">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {ORDERED_FPS.map(({ idx, fps }) => (
                    <SelectItem key={idx} value={String(idx)}>
                      {fps ? `${fps} FPS` : "自动"}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>
          <p className="text-xs leading-5 text-muted-foreground">
            {minFps ? "画面静止时按最低帧率刷新。" : "画面静止时暂停渲染。"}
            新帧到达后自动提速，最高跟随显示器刷新率。
          </p>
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
              <Activity className="h-3.5 w-3.5 text-muted-foreground" />
              游戏内状态栏
            </span>
            <Switch
              checked={showFpsOverlay}
              onCheckedChange={onShowFpsOverlayChange}
              aria-label="启用游戏内状态栏"
            />
          </div>
          {showFpsOverlay && (
            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 pt-2">
              <span className="text-[11px] text-muted-foreground">位置 · Shift + F8</span>
              <div className="flex items-center gap-1">
                {HUD_CORNERS.map((c) => (
                  <Button
                    key={c.id}
                    aria-pressed={fpsOverlayPosition === c.id}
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
        <ScreenshotSettings {...screenshot} />
      </CardContent>
    </Card>
  );
}
