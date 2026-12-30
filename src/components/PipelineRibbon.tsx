import { motion } from "framer-motion";
import { SlidersHorizontal, AlertTriangle, Layers } from "lucide-react";
import {
  EFFECT_META,
  estimateChainLocal,
  getParamVal,
  type Profile,
  type Size2D,
} from "../types/sumi";
import { Button } from "./ui/Button";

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
    <div className="sumi-glass rounded-2xl p-4">
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <Layers className="h-4 w-4 shrink-0 text-[#8ee8ca]" />
          <span className="truncate text-[13px] font-medium text-[#e4eef6]">
            滤镜流水线
          </span>
          <span className="rounded-md bg-white/[0.05] px-1.5 py-0.5 font-mono-num text-[11px] text-[#90a4ba]">
            {activeSteps.length} 步
          </span>
          <span
            className={`rounded-md px-1.5 py-0.5 font-mono-num text-[11px] ${
              est.overflow
                ? "bg-[#f07d87]/15 text-[#f7a6ad]"
                : est.vramMb > 420
                  ? "bg-[#f3c16c]/15 text-[#f3c16c]"
                  : "bg-[#8ee8ca]/10 text-[#9cecd1]"
            }`}
          >
            {est.overflow ? "尺寸超限" : `≈ ${Math.round(est.vramMb)} MiB`}
          </span>
        </div>

        <Button size="sm" variant="secondary" onClick={onEditChain}>
          <SlidersHorizontal className="h-3.5 w-3.5 text-[#8ee8ca]" />
          编排顺序
        </Button>
      </div>

      {/* Animated Node Chain */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
        {/* Input Node */}
        <div className="shrink-0 rounded-xl border border-white/10 bg-[#121822] px-2.5 py-1.5">
          <div className="text-[10px] uppercase tracking-wider text-[#6f8299]">输入</div>
          <div className="font-mono-num text-xs font-medium text-[#d8e6f2]">
            {inputSize.width}×{inputSize.height}
          </div>
        </div>

        {activeSteps.length === 0 ? (
          <>
            <Connector />
            <div className="shrink-0 rounded-xl border border-dashed border-white/12 bg-white/[0.02] px-3 py-1.5 text-xs text-[#889bb0]">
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

            const badgeColor =
              meta.category === "cnn"
                ? "text-[#8ee8ca] border-[#8ee8ca]/25 bg-[#8ee8ca]/10"
                : meta.category === "sharpen"
                  ? "text-[#f3c16c] border-[#f3c16c]/25 bg-[#f3c16c]/10"
                  : meta.category === "color"
                    ? "text-[#d4a5ff] border-[#d4a5ff]/25 bg-[#d4a5ff]/10"
                    : "text-[#7ec2f8] border-[#7ec2f8]/25 bg-[#7ec2f8]/10";

            return (
              <div key={`${step.kind}-${idx}`} className="flex shrink-0 items-center gap-1.5">
                <Connector />
                <motion.button
                  type="button"
                  onClick={onEditChain}
                  whileHover={{ y: -1.5, borderColor: "rgba(142,232,202,0.42)" }}
                  transition={{ type: "spring", stiffness: 450, damping: 28 }}
                  className="group flex flex-col items-start rounded-xl border border-white/10 bg-[#18202d]/90 px-2.5 py-1.5 text-left transition-colors cursor-pointer"
                >
                  <div className="flex items-center gap-1.5">
                    <span
                      className={`rounded px-1 py-[1px] font-mono-num text-[9.5px] font-semibold border ${badgeColor}`}
                    >
                      {meta.tag}
                    </span>
                    <span className="text-xs font-medium text-[#e4eef6] group-hover:text-[#b7fce3]">
                      {meta.shortLabel}
                    </span>
                  </div>
                  <div className="mt-0.5 font-mono-num text-[10.5px] text-[#7f93a8]">
                    {detail}
                  </div>
                </motion.button>
              </div>
            );
          })
        )}

        <Connector />

        {/* Final Output Node */}
        <div
          className={`shrink-0 rounded-xl border px-2.5 py-1.5 ${
            est.overflow
              ? "border-[#f07d87]/35 bg-[#f07d87]/10"
              : "border-[#8ee8ca]/30 bg-[#8ee8ca]/10"
          }`}
        >
          <div className="flex items-center gap-1 text-[10px] uppercase tracking-wider text-[#8ee8ca]">
            {est.overflow && <AlertTriangle className="h-3 w-3 text-[#f07d87]" />}
            输出
          </div>
          <div className="font-mono-num text-xs font-semibold text-[#d2fff0]">
            {est.overflow ? "超出上限" : `${finalSize.width}×${finalSize.height}`}
          </div>
        </div>
      </div>
    </div>
  );
}

function Connector() {
  return (
    <div className="relative flex h-4 w-5 shrink-0 items-center justify-center overflow-hidden">
      <div className="h-[1.5px] w-full bg-gradient-to-r from-[#8ee8ca]/20 via-[#8ee8ca]/45 to-[#8ee8ca]/20" />
      <span className="animate-flow-dot absolute left-0 h-1.5 w-1.5 rounded-full bg-[#b5fae3] shadow-[0_0_6px_#8ee8ca]" />
    </div>
  );
}
