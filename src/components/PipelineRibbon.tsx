import { AlertTriangle, ArrowRight, SlidersHorizontal } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import {
  EFFECT_META,
  estimateChainLocal,
  getParamVal,
  type Profile,
  type Size2D,
} from "@/types/sumi";

interface PipelineRibbonProps {
  profile: Profile;
  inputSize: Size2D;
  targetSize: Size2D;
  onEditChain: () => void;
}

export function PipelineRibbon({
  profile,
  inputSize,
  targetSize,
  onEditChain,
}: PipelineRibbonProps) {
  const activeSteps = profile.steps.filter((s) => s.enabled);
  const est = estimateChainLocal(profile.steps, inputSize, targetSize);
  const finalSize = est.sizes[est.sizes.length - 1] ?? inputSize;
  const vramPct = Math.min(100, (est.vramMb / 768) * 100);

  return (
    <Card className="flex flex-col">
      <CardHeader className="flex-row items-center justify-between space-y-0">
        <div>
          <CardTitle className="flex items-center gap-2">
            着色器流水线
            <Badge variant="secondary" className="font-mono-num">
              {activeSteps.length} 步
            </Badge>
          </CardTitle>
          <CardDescription>{profile.name}</CardDescription>
        </div>
        <Button size="sm" variant="outline" onClick={onEditChain}>
          <SlidersHorizontal className="h-3.5 w-3.5" />
          编排顺序
        </Button>
      </CardHeader>

      <CardContent className="flex flex-1 flex-col justify-between gap-4">
        {/* Step Nodes */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="rounded-lg border border-border bg-muted/40 px-2.5 py-1.5">
            <div className="text-[10px] text-muted-foreground">输入</div>
            <div className="font-mono-num text-xs font-medium">
              {inputSize.width}×{inputSize.height}
            </div>
          </div>

          {activeSteps.length === 0 ? (
            <>
              <ArrowRight className="h-3.5 w-3.5 text-muted-foreground" />
              <div className="rounded-lg border border-dashed border-border px-3 py-2 text-xs text-muted-foreground">
                直通原图（无滤镜）
              </div>
            </>
          ) : (
            activeSteps.map((step, idx) => {
              const meta = EFFECT_META[step.kind] ?? EFFECT_META[0];
              const out = est.sizes[idx + 1];
              const detail =
                (step.kind === 4 || step.kind === 29 || step.kind === 31) && meta.specs[0]
                  ? `锐度 ${getParamVal(step, meta.specs[0]).toFixed(2)}`
                  : (step.kind === 8 || step.kind === 32) && meta.specs[meta.specs.length - 1]
                    ? `抗振铃 ${getParamVal(step, meta.specs[meta.specs.length - 1]).toFixed(2)}`
                    : out
                      ? `${out.width}×${out.height}`
                      : "超限";

              const badgeVariant =
                meta.category === "vn_neural" ||
                meta.category === "anime4k" ||
                meta.category === "classic_neural"
                  ? "emerald"
                  : meta.category === "sharpen"
                    ? "amber"
                    : meta.category === "spatial_sr" || meta.category === "resample"
                      ? "sky"
                      : "secondary";

              return (
                <div key={`${step.kind}-${idx}`} className="flex items-center gap-2">
                  <ArrowRight className="h-3.5 w-3.5 text-muted-foreground/70" />
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <button
                        type="button"
                        onClick={onEditChain}
                        className="flex flex-col items-start rounded-lg border border-border bg-background px-2.5 py-1.5 text-left transition-colors hover:bg-accent cursor-pointer"
                      >
                        <div className="flex items-center gap-1.5">
                          <Badge
                            variant={badgeVariant}
                            className="px-1 py-0 font-mono-num text-[9.5px]"
                          >
                            {meta.tag}
                          </Badge>
                          <span className="text-xs font-medium">{meta.shortLabel}</span>
                        </div>
                        <span className="mt-0.5 font-mono-num text-[10.5px] text-muted-foreground">
                          {detail}
                        </span>
                      </button>
                    </TooltipTrigger>
                    <TooltipContent className="max-w-xs">
                      <div className="font-mono-num text-[11px] font-medium">{meta.id}</div>
                      <div className="mt-0.5 text-muted-foreground">{meta.description}</div>
                    </TooltipContent>
                  </Tooltip>
                </div>
              );
            })
          )}

          <ArrowRight className="h-3.5 w-3.5 text-muted-foreground/70" />

          <div
            className={`rounded-lg border px-2.5 py-1.5 ${
              est.overflow
                ? "border-destructive/40 bg-destructive/10 text-destructive"
                : "border-foreground/20 bg-secondary"
            }`}
          >
            <div className="flex items-center gap-1 text-[10px] text-muted-foreground">
              {est.overflow && <AlertTriangle className="h-3 w-3 text-destructive" />}
              输出
            </div>
            <div className="font-mono-num text-xs font-semibold">
              {est.overflow ? "超出上限" : `${finalSize.width}×${finalSize.height}`}
            </div>
          </div>
        </div>

        {/* VRAM Telemetry Meter */}
        <div className="space-y-1.5 rounded-lg border border-border/70 bg-muted/25 px-3 py-2.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-muted-foreground">中间纹理池显存估算</span>
            <span className="font-mono-num font-medium">
              {est.overflow ? "超出上限" : `${Math.round(est.vramMb)} / 768 MiB`}
            </span>
          </div>
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-secondary">
            <div
              className={`h-full rounded-full transition-all duration-300 ${
                est.overflow || vramPct > 85
                  ? "bg-destructive"
                  : vramPct > 55
                    ? "bg-amber-500"
                    : "bg-primary"
              }`}
              style={{ width: `${vramPct}%` }}
            />
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
