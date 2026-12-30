import { useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion, Reorder } from "framer-motion";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Copy,
  GripVertical,
  Plus,
  RotateCcw,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import {
  computeStepOutput,
  createStep,
  EFFECT_META,
  estimateChainLocal,
  getParamVal,
  SCALE_LABELS,
  type Profile,
  type Size2D,
  type Step,
} from "../types/sumi";
import { Button } from "./ui/Button";
import { Select } from "./ui/Select";
import { Slider } from "./ui/Slider";
import { Switch } from "./ui/Switch";

interface KeyedStep {
  uid: string;
  step: Step;
}

interface ChainStudioModalProps {
  open: boolean;
  initialProfile: Profile;
  inputSize: Size2D;
  targetSize: Size2D;
  liveMode: boolean;
  onCancel: () => void;
  onSave: (profile: Profile) => void;
}

let uidCounter = 1;
const nextUid = () => `step-${uidCounter++}`;

export function ChainStudioModal({
  open,
  initialProfile,
  inputSize,
  targetSize,
  liveMode,
  onCancel,
  onSave,
}: ChainStudioModalProps) {
  const [name, setName] = useState(initialProfile.name);
  const [items, setItems] = useState<KeyedStep[]>([]);
  const [selectedUid, setSelectedUid] = useState<string | null>(null);
  const [addKind, setAddKind] = useState<number>(0);

  useEffect(() => {
    if (!open) return;
    setName(initialProfile.name);
    const keyed = initialProfile.steps.map((s) => ({
      uid: nextUid(),
      step: { ...s, params: { ...s.params } },
    }));
    setItems(keyed);
    setSelectedUid(keyed[0]?.uid ?? null);
  }, [open, initialProfile]);

  const selectedIndex = items.findIndex((i) => i.uid === selectedUid);
  const selectedItem = selectedIndex >= 0 ? items[selectedIndex] : null;

  const steps = useMemo(() => items.map((i) => i.step), [items]);
  const estimate = useMemo(
    () => estimateChainLocal(steps, inputSize, targetSize),
    [steps, inputSize, targetSize]
  );

  // Per-step output dimensions preview
  const stepDimensions = useMemo(() => {
    let cur = inputSize;
    return items.map(({ step }) => {
      if (!step.enabled) return { before: cur, after: cur };
      const next = computeStepOutput(step, cur, targetSize);
      const pair = { before: cur, after: next };
      cur = next;
      return pair;
    });
  }, [items, inputSize, targetSize]);

  const updateSelected = (mutator: (s: Step) => Step) => {
    if (!selectedUid) return;
    setItems((prev) =>
      prev.map((it) => (it.uid === selectedUid ? { ...it, step: mutator(it.step) } : it))
    );
  };

  const addStep = () => {
    const newItem: KeyedStep = { uid: nextUid(), step: createStep(addKind) };
    setItems((prev) => [...prev, newItem]);
    setSelectedUid(newItem.uid);
  };

  const moveSelected = (delta: -1 | 1) => {
    if (selectedIndex < 0) return;
    const to = selectedIndex + delta;
    if (to < 0 || to >= items.length) return;
    setItems((prev) => {
      const next = [...prev];
      const [moved] = next.splice(selectedIndex, 1);
      next.splice(to, 0, moved);
      return next;
    });
  };

  const duplicateSelected = () => {
    if (selectedIndex < 0) return;
    const src = items[selectedIndex].step;
    const dup: KeyedStep = {
      uid: nextUid(),
      step: { ...src, params: { ...src.params } },
    };
    setItems((prev) => {
      const next = [...prev];
      next.splice(selectedIndex + 1, 0, dup);
      return next;
    });
    setSelectedUid(dup.uid);
  };

  const removeSelected = () => {
    if (selectedIndex < 0) return;
    const nextList = items.filter((_, i) => i !== selectedIndex);
    setItems(nextList);
    const nextSel = nextList[Math.min(selectedIndex, nextList.length - 1)]?.uid ?? null;
    setSelectedUid(nextSel);
  };

  const handleSave = () => {
    const trimmed = name.trim();
    if (!trimmed) return;
    onSave({ name: trimmed, steps: items.map((i) => i.step) });
  };

  const vramRatio = Math.min(100, (estimate.vramMb / 768) * 100);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          className="fixed inset-0 z-40 flex items-center justify-center bg-[#05070b]/78 p-5 backdrop-blur-md"
        >
          <motion.div
            role="dialog"
            aria-modal="true"
            aria-label="编辑滤镜顺序"
            initial={{ opacity: 0, scale: 0.95, y: 14 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 10 }}
            transition={{ type: "spring", stiffness: 420, damping: 32 }}
            className="sumi-glass flex h-[min(640px,90vh)] w-[min(940px,94vw)] flex-col overflow-hidden rounded-2xl border border-[#8ee8ca]/22 shadow-[0_32px_90px_-16px_rgba(0,0,0,0.85)]"
          >
            {/* Header */}
            <div className="flex items-center justify-between gap-4 border-b border-white/[0.07] px-5 py-3.5">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <span className="shrink-0 text-xs font-medium text-[#8ee8ca]">方案名称</span>
                <input
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="输入方案名称"
                  className="h-9 max-w-[320px] flex-1 rounded-lg border border-white/12 bg-[#0e141d] px-3 text-sm font-medium text-[#eef6fb] focus:border-[#8ee8ca]/55 focus:outline-none"
                />
                {liveMode && (
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-[#8ee8ca]/35 bg-[#8ee8ca]/12 px-2.5 py-0.5 text-[11px] font-medium text-[#b7fce3]">
                    <Sparkles className="h-3 w-3" />
                    F7 实时热更新
                  </span>
                )}
              </div>
              <button
                type="button"
                onClick={onCancel}
                className="rounded-lg p-1.5 text-[#8194a9] transition-colors hover:bg-white/[0.06] hover:text-[#eef6fb] cursor-pointer"
                aria-label="关闭编辑器"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            {/* Body Split Columns */}
            <div className="grid min-h-0 flex-1 grid-cols-12 divide-x divide-white/[0.06]">
              {/* Left Column: Reorderable Step Stack */}
              <div className="col-span-7 flex min-h-0 flex-col p-4">
                <div className="mb-3 flex gap-2">
                  <Select
                    ariaLabel="选择要添加的滤镜"
                    className="flex-1"
                    triggerClassName="rounded-lg text-xs"
                    value={addKind}
                    onChange={(v) => setAddKind(Number(v))}
                    options={EFFECT_META.map((m) => ({
                      value: m.kind,
                      label: m.label,
                      hint: m.tag,
                    }))}
                  />
                  <Button size="md" variant="secondary" onClick={addStep}>
                    <Plus className="h-3.5 w-3.5 text-[#8ee8ca]" />
                    添加步骤
                  </Button>
                </div>

                {/* Drag-and-drop list */}
                <div className="min-h-0 flex-1 overflow-y-auto pr-1">
                  {items.length === 0 ? (
                    <div className="flex h-full flex-col items-center justify-center rounded-xl border border-dashed border-white/12 bg-[#0e131b]/60 p-6 text-center">
                      <p className="text-sm font-medium text-[#cedbe7]">空滤镜链</p>
                      <p className="mt-1 text-xs text-[#798ca2]">
                        空列表将直接显示原图，点击上方「添加步骤」编排着色器流水线。
                      </p>
                    </div>
                  ) : (
                    <Reorder.Group
                      axis="y"
                      values={items}
                      onReorder={setItems}
                      className="flex flex-col gap-2"
                    >
                      {items.map((item, idx) => {
                        const meta = EFFECT_META[item.step.kind];
                        const isSelected = item.uid === selectedUid;
                        const dims = stepDimensions[idx];
                        return (
                          <Reorder.Item
                            key={item.uid}
                            value={item}
                            onClick={() => setSelectedUid(item.uid)}
                            whileDrag={{
                              scale: 1.02,
                              boxShadow: "0 16px 32px -8px rgba(0,0,0,0.7)",
                              zIndex: 20,
                            }}
                            className={`flex items-center gap-2.5 rounded-xl border px-3 py-2.5 transition-colors cursor-grab active:cursor-grabbing ${
                              isSelected
                                ? "border-[#8ee8ca]/50 bg-[#1a2f34]/90"
                                : "border-white/[0.08] bg-[#131924]/85 hover:border-white/16"
                            } ${!item.step.enabled ? "opacity-55" : ""}`}
                          >
                            <GripVertical className="h-4 w-4 shrink-0 text-[#607389]" />
                            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-md bg-white/[0.06] font-mono-num text-[11px] text-[#9eb2c7]">
                              {idx + 1}
                            </span>

                            <div className="min-w-0 flex-1">
                              <div className="flex items-center gap-2">
                                <span className="truncate text-[13px] font-medium text-[#e9f2f9]">
                                  {meta.label}
                                </span>
                                <span className="shrink-0 rounded border border-white/10 bg-white/[0.04] px-1.5 py-[1px] font-mono-num text-[9.5px] text-[#8ee8ca]">
                                  {meta.tag}
                                </span>
                              </div>
                              <div className="mt-0.5 font-mono-num text-[11px] text-[#7c90a6]">
                                {item.step.enabled
                                  ? `${dims.before.width}×${dims.before.height} → ${dims.after.width}×${dims.after.height}`
                                  : "已暂时停用（保留参数）"}
                              </div>
                            </div>

                            <Switch
                              size="sm"
                              checked={item.step.enabled}
                              ariaLabel={`启用或停用 ${meta.label}`}
                              onChange={(en) =>
                                setItems((prev) =>
                                  prev.map((x) =>
                                    x.uid === item.uid
                                      ? { ...x, step: { ...x.step, enabled: en } }
                                      : x
                                  )
                                )
                              }
                            />
                          </Reorder.Item>
                        );
                      })}
                    </Reorder.Group>
                  )}
                </div>

                {/* Step Manipulation Toolbar */}
                <div className="mt-3 flex items-center gap-2 border-t border-white/[0.06] pt-3">
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={selectedIndex <= 0}
                    onClick={() => moveSelected(-1)}
                  >
                    <ArrowUp className="h-3.5 w-3.5" />
                    上移
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={selectedIndex < 0 || selectedIndex >= items.length - 1}
                    onClick={() => moveSelected(1)}
                  >
                    <ArrowDown className="h-3.5 w-3.5" />
                    下移
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!selectedItem}
                    onClick={duplicateSelected}
                  >
                    <Copy className="h-3.5 w-3.5" />
                    复制
                  </Button>
                  <div className="flex-1" />
                  <Button
                    size="sm"
                    variant="danger"
                    disabled={!selectedItem}
                    onClick={removeSelected}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    移除
                  </Button>
                </div>
              </div>

              {/* Right Column: Animated Parameter Inspector */}
              <div className="col-span-5 flex min-h-0 flex-col overflow-y-auto bg-[#0f151e]/60 p-4">
                <AnimatePresence mode="wait">
                  {selectedItem ? (
                    <motion.div
                      key={selectedItem.uid}
                      initial={{ opacity: 0, x: 8 }}
                      animate={{ opacity: 1, x: 0 }}
                      exit={{ opacity: 0, x: -6 }}
                      transition={{ duration: 0.15 }}
                      className="flex flex-col gap-4"
                    >
                      {(() => {
                        const s = selectedItem.step;
                        const meta = EFFECT_META[s.kind];
                        return (
                          <>
                            <div className="rounded-xl border border-white/[0.07] bg-[#141c27]/90 p-3">
                              <div className="font-mono-num text-[11px] text-[#8ee8ca]">
                                {meta.id}
                              </div>
                              <p className="mt-1 text-xs leading-relaxed text-[#94a8bd]">
                                {meta.description}
                              </p>
                            </div>

                            {meta.scalable ? (
                              <div className="flex flex-col gap-3">
                                <div>
                                  <label className="mb-1.5 block text-xs font-medium text-[#9fb2c6]">
                                    输出尺寸策略
                                  </label>
                                  <div className="grid grid-cols-2 gap-1.5">
                                    {SCALE_LABELS.map((label, idx) => (
                                      <button
                                        key={label}
                                        type="button"
                                        onClick={() =>
                                          updateSelected((cur) => ({
                                            ...cur,
                                            scalingType: idx,
                                            x: idx === 2 ? targetSize.width : 1,
                                            y: idx === 2 ? targetSize.height : 1,
                                          }))
                                        }
                                        className={`rounded-lg border px-2.5 py-1.5 text-left text-xs transition-colors cursor-pointer ${
                                          s.scalingType === idx
                                            ? "border-[#8ee8ca]/48 bg-[#8ee8ca]/15 font-medium text-[#c8fdec]"
                                            : "border-white/8 bg-[#121924] text-[#8ea1b5] hover:border-white/18 hover:text-[#dce7f2]"
                                        }`}
                                      >
                                        {label}
                                      </button>
                                    ))}
                                  </div>
                                </div>

                                {s.scalingType <= 2 && (
                                  <div className="grid grid-cols-2 gap-2.5">
                                    <NumericField
                                      label={s.scalingType === 2 ? "宽度 (px)" : "横向倍率"}
                                      value={s.x}
                                      min={s.scalingType === 2 ? 1 : 0.01}
                                      max={s.scalingType === 2 ? 16384 : 32}
                                      step={s.scalingType === 2 ? 1 : 0.05}
                                      onChange={(v) =>
                                        updateSelected((cur) => ({ ...cur, x: v }))
                                      }
                                    />
                                    <NumericField
                                      label={s.scalingType === 2 ? "高度 (px)" : "纵向倍率"}
                                      value={s.y}
                                      min={s.scalingType === 2 ? 1 : 0.01}
                                      max={s.scalingType === 2 ? 16384 : 32}
                                      step={s.scalingType === 2 ? 1 : 0.05}
                                      onChange={(v) =>
                                        updateSelected((cur) => ({ ...cur, y: v }))
                                      }
                                    />
                                  </div>
                                )}
                              </div>
                            ) : (
                              <div className="rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2 text-xs text-[#899db2]">
                                {meta.isDouble
                                  ? "固定将上一步宽高放大为 2 倍（Pixel Shuffle）。"
                                  : "保持上一步的分辨率不变。"}
                              </div>
                            )}

                            {/* Shader Uniforms */}
                            {meta.specs.length > 0 && (
                              <div className="flex flex-col gap-3">
                                <div className="text-xs font-medium text-[#9fb2c6]">
                                  滤镜参数
                                </div>
                                {meta.specs.map((spec) => {
                                  const val = getParamVal(s, spec);
                                  return (
                                    <div key={spec.key} className="flex flex-col gap-1">
                                      <div className="flex items-center justify-between text-xs">
                                        <span className="text-[#c8d6e4]">{spec.label}</span>
                                        <input
                                          type="number"
                                          value={Number(val.toFixed(3))}
                                          min={spec.min}
                                          max={spec.max}
                                          step={spec.step ?? 0.01}
                                          onChange={(e) => {
                                            const n = Number(e.target.value);
                                            if (!Number.isFinite(n)) return;
                                            const clamped = Math.min(
                                              spec.max,
                                              Math.max(spec.min, n)
                                            );
                                            updateSelected((cur) => ({
                                              ...cur,
                                              params: { ...cur.params, [spec.key]: clamped },
                                            }));
                                          }}
                                          className="h-6 w-20 rounded-md border border-white/10 bg-[#0c1119] px-1.5 text-right font-mono-num text-[11.5px] text-[#a7f4da] focus:border-[#8ee8ca]/50 focus:outline-none"
                                        />
                                      </div>
                                      <Slider
                                        value={val}
                                        min={spec.min}
                                        max={spec.max}
                                        step={spec.step ?? 0.01}
                                        ariaLabel={spec.label}
                                        onChange={(v) =>
                                          updateSelected((cur) => ({
                                            ...cur,
                                            params: { ...cur.params, [spec.key]: v },
                                          }))
                                        }
                                      />
                                    </div>
                                  );
                                })}
                              </div>
                            )}

                            <Button
                              size="sm"
                              variant="ghost"
                              onClick={() =>
                                updateSelected((cur) => {
                                  const fresh = createStep(cur.kind);
                                  fresh.enabled = cur.enabled;
                                  return fresh;
                                })
                              }
                              className="self-start text-xs text-[#8ea3b8]"
                            >
                              <RotateCcw className="h-3.5 w-3.5" />
                              重置此步参数
                            </Button>
                          </>
                        );
                      })()}
                    </motion.div>
                  ) : (
                    <motion.div
                      key="empty"
                      initial={{ opacity: 0 }}
                      animate={{ opacity: 1 }}
                      className="flex h-full items-center justify-center text-xs text-[#73869c]"
                    >
                      选择左侧步骤以调整参数与尺寸策略
                    </motion.div>
                  )}
                </AnimatePresence>
              </div>
            </div>

            {/* Footer Telemetry & Actions */}
            <div className="flex flex-col gap-2.5 border-t border-white/[0.07] bg-[#0e131b]/90 px-5 py-3.5">
              <div className="flex items-center justify-between gap-4 text-xs">
                <div className="flex min-w-0 items-center gap-1.5 overflow-x-auto font-mono-num text-[11.5px] text-[#9decd2]">
                  <span className="shrink-0 text-[#7d91a7]">尺寸预估</span>
                  {estimate.sizes.map((sz, i) => (
                    <span key={i} className="flex shrink-0 items-center gap-1.5">
                      {i > 0 && <span className="text-[#56697e]">→</span>}
                      <span>
                        {sz.width}×{sz.height}
                      </span>
                    </span>
                  ))}
                  {estimate.overflow && (
                    <span className="flex shrink-0 items-center gap-1 text-[#f07d87]">
                      <AlertTriangle className="h-3.5 w-3.5" />
                      尺寸过大，请减小倍率
                    </span>
                  )}
                </div>

                {/* 768 MiB Pool Meter */}
                <div className="flex shrink-0 items-center gap-2">
                  <div className="h-1.5 w-24 overflow-hidden rounded-full bg-white/10">
                    <div
                      className={`h-full rounded-full transition-all duration-300 ${
                        estimate.overflow || vramRatio > 85
                          ? "bg-[#f07d87]"
                          : vramRatio > 55
                            ? "bg-[#f3c16c]"
                            : "bg-[#8ee8ca]"
                      }`}
                      style={{ width: `${vramRatio}%` }}
                    />
                  </div>
                  <span className="font-mono-num text-[11px] text-[#8da1b6]">
                    {Math.round(estimate.vramMb)} / 768 MiB
                  </span>
                </div>
              </div>

              <div className="flex items-center justify-between">
                <span className="text-[11.5px] text-[#73869c]">
                  拖动左侧卡片排序 · 取消开关可保留参数并暂时停用
                </span>
                <div className="flex items-center gap-2">
                  <Button variant="ghost" onClick={onCancel}>
                    取消
                  </Button>
                  <Button
                    variant="primary"
                    disabled={!name.trim() || estimate.overflow}
                    onClick={handleSave}
                  >
                    {liveMode ? "保存并热更新映窗" : "保存方案"}
                  </Button>
                </div>
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function NumericField({
  label,
  value,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
}) {
  return (
    <div>
      <label className="mb-1 block text-[11.5px] text-[#95a8bd]">{label}</label>
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const n = Number(e.target.value);
          if (Number.isFinite(n)) {
            onChange(Math.min(max, Math.max(min, n)));
          }
        }}
        className="h-8 w-full rounded-lg border border-white/10 bg-[#0c1119] px-2.5 font-mono-num text-xs text-[#e8f2f9] focus:border-[#8ee8ca]/50 focus:outline-none"
      />
    </div>
  );
}
