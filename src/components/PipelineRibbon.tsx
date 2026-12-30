import { motion } from "framer-motion";
import { AlertTriangle, Layers, SlidersHorizontal } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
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

  return (
    <Card className="p-4">
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <Layers className="h-4 w-4 shrink-0 text-primary" />
          <span className="truncate text-[13px] font-medium text-foreground">滤镜流水线</span>
          <Badge variant="secondary" className="rounded-md px-1.5 py-0 font-mono-num">
            {activeSteps.length} 步
          </Badge>
          <Tooltip>
            <TooltipTrigger asChild>
              <Badge
                variant={
                  est.overflow ? "destructive" : est.vramMb > 420 ? "warning" : "default"
                }
                className="rounded-md px-1.5 py-0 font-mono-num"
              >
                {est.overflow ? "尺寸超限" : `≈ ${Math.round(est.vramMb)} MiB`}
              </Badge>
            </TooltipTrigger>
            <TooltipContent>中间帧缓冲纹理池估算（上限 768 MiB）</TooltipContent>
          </Tooltip>
        </div>

        <Button size="sm" variant="outline" onClick={onEditChain}>
          <SlidersHorizontal className="h-3.5 w-3.5 text-primary" />
          编排顺序
        </Button>
      </div>

      <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
        <div className="shrink-0 rounded-xl border border-border bg-[#0e141d] px-2.5 py-1.5">
          <div className="text-[10px] uppercase tracking-wider text-muted-foreground">输入</div>
          <div className="font-mono-num text-xs font-medium text-foreground">
            {inputSize.width}×{inputSize.height}
          </div>
        </div>

        {activeSteps.length === 0 ? (
          <>
            <Connector />
            <div className="shrink-0 rounded-xl border border-dashed border-border bg-white/[0.02] px-3 py-1.5 text-xs text-muted-foreground">
              直通原图（无滤镜）
            </div>
          </>
        ) : (
          activeSteps.map((step, idx) => {
            const meta = EFFECT_META[step.kind];
            const out = est.sizes[idx + 1];
            const detail =
              step.kind === 4 && meta.specs[0]
                ? `锐度 ${getParamVal(step, meta.specs[0]).toFixed(2)}`
                : step.kind === 8 && meta.specs[0]
                  ? `抗振铃 ${getParamVal(step, meta.specs[0]).toFixed(2)}`
                  : out
                    ? `${out.width}×${out.height}`
                    : "超限";

            const badgeVariant =
              meta.category === "cnn"
                ? "default"
                : meta.category === "sharpen"
                  ? "warning"
                  : meta.category === "resample"
                    ? "info"
                    : "secondary";

            return (
              <div key={`${step.kind}-${idx}`} className="flex shrink-0 items-center gap-1.5">
                <Connector />
                <Tooltip>
                  <TooltipTrigger asChild>
                    <motion.button
                      type="button"
                      onClick={onEditChain}
                      whileHover={{ y: -1.5 }}
                      transition={{ type: "spring", stiffness: 460, damping: 28 }}
                      className="group flex flex-col items-start rounded-xl border border-border bg-secondary/60 px-2.5 py-1.5 text-left transition-colors hover:border-primary/45 hover:bg-secondary cursor-pointer"
                    >
                      <div className="flex items-center gap-1.5">
                        <Badge
                          variant={badgeVariant}
                          className="rounded px-1 py-0 font-mono-num text-[9.5px]"
                        >
                          {meta.tag}
                        </Badge>
                        <span className="text-xs font-medium text-foreground group-hover:text-primary">
                          {meta.shortLabel}
                        </span>
                      </div>
                      <div className="mt-0.5 font-mono-num text-[10.5px] text-muted-foreground">
                        {detail}
                      </div>
                    </motion.button>
                  </TooltipTrigger>
                  <TooltipContent className="max-w-xs">
                    <div className="font-mono-num text-[11px] text-primary">{meta.id}</div>
                    <div className="mt-0.5 text-muted-foreground">{meta.description}</div>
                  </TooltipContent>
                </Tooltip>
              </div>
            );
          })
        )}

        <Connector />

        <div
          className={`shrink-0 rounded-xl border px-2.5 py-1.5 ${
            est.overflow
              ? "border-destructive/40 bg-destructive/12"
              : "border-primary/32 bg-primary/10"
          }`}
        >
          <div className="flex items-center gap-1 text-[10px] uppercase tracking-wider text-primary">
            {est.overflow && <AlertTriangle className="h-3 w-3 text-destructive" />}
            输出
          </div>
          <div className="font-mono-num text-xs font-semibold text-[#d2fff0]">
            {est.overflow ? "超出上限" : `${finalSize.width}×${finalSize.height}`}
          </div>
        </div>
      </div>
    </Card>
  );
}

function Connector() {
  return (
    <div className="relative flex h-4 w-5 shrink-0 items-center justify-center overflow-hidden">
      <div className="h-[1.5px] w-full bg-gradient-to-r from-primary/20 via-primary/45 to-primary/20" />
      <span className="animate-flow-dot absolute left-0 h-1.5 w-1.5 rounded-full bg-[#b5fae3] shadow-[0_0_6px_#8ee8ca]" />
    </div>
  );
}
