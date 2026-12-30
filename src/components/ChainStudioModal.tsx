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
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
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
} from "@/types/sumi";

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
    setSelectedUid(nextList[Math.min(selectedIndex, nextList.length - 1)]?.uid ?? null);
  };

  const handleSave = () => {
    const trimmed = name.trim();
    if (!trimmed) return;
    onSave({ name: trimmed, steps: items.map((i) => i.step) });
  };

  const vramRatio = Math.min(100, (estimate.vramMb / 768) * 100);

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && onCancel()}>
      <DialogContent className="flex h-[min(640px,90vh)] w-[min(940px,94vw)] flex-col overflow-hidden p-0">
        <DialogTitle className="sr-only">编辑滤镜顺序</DialogTitle>
        <DialogDescription className="sr-only">
          调整滤镜执行顺序、尺寸策略与着色器参数
        </DialogDescription>

        {/* Header */}
        <div className="flex items-center gap-3 border-b border-border px-5 py-3.5 pr-12">
          <Label htmlFor="sumi-profile-name" className="shrink-0 text-primary">
            方案名称
          </Label>
          <Input
            id="sumi-profile-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="输入方案名称"
            className="max-w-[320px] font-medium"
          />
          {liveMode && (
            <Badge variant="default" className="py-1">
              <Sparkles className="h-3 w-3" />
              F7 实时热更新
            </Badge>
          )}
        </div>

        {/* Body Split Columns */}
        <div className="grid min-h-0 flex-1 grid-cols-12 divide-x divide-border">
          {/* Left Column: Reorderable Step Stack */}
          <div className="col-span-7 flex min-h-0 flex-col p-4">
            <div className="mb-3 flex gap-2">
              <Select
                value={String(addKind)}
                onValueChange={(v) => setAddKind(Number(v))}
              >
                <SelectTrigger aria-label="选择要添加的滤镜" className="flex-1 rounded-lg text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {EFFECT_META.map((m) => (
                    <SelectItem key={m.kind} value={String(m.kind)}>
                      <span>{m.label}</span>
                      <span className="ml-2 font-mono-num text-[10.5px] text-primary/80">
                        {m.tag}
                      </span>
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>

              <Button variant="outline" onClick={addStep}>
                <Plus className="h-3.5 w-3.5 text-primary" />
                添加步骤
              </Button>
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto pr-1">
              {items.length === 0 ? (
                <div className="flex h-full flex-col items-center justify-center rounded-xl border border-dashed border-border bg-[#0d121a]/65 p-6 text-center">
                  <p className="text-sm font-medium text-foreground">空滤镜链</p>
                  <p className="mt-1 text-xs text-muted-foreground">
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
                          boxShadow: "0 16px 32px -8px rgba(0,0,0,0.75)",
                          zIndex: 20,
                        }}
                        className={`flex items-center gap-2.5 rounded-xl border px-3 py-2.5 transition-colors cursor-grab active:cursor-grabbing ${
                          isSelected
                            ? "border-primary/50 bg-accent/85"
                            : "border-border/80 bg-[#121822]/85 hover:border-border"
                        } ${!item.step.enabled ? "opacity-55" : ""}`}
                      >
                        <GripVertical className="h-4 w-4 shrink-0 text-muted-foreground/65" />
                        <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-md bg-white/[0.06] font-mono-num text-[11px] text-muted-foreground">
                          {idx + 1}
                        </span>

                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <span className="truncate text-[13px] font-medium text-foreground">
                              {meta.label}
                            </span>
                            <Badge
                              variant="default"
                              className="shrink-0 rounded px-1.5 py-0 font-mono-num text-[9.5px]"
                            >
                              {meta.tag}
                            </Badge>
                          </div>
                          <div className="mt-0.5 font-mono-num text-[11px] text-muted-foreground">
                            {item.step.enabled
                              ? `${dims.before.width}×${dims.before.height} → ${dims.after.width}×${dims.after.height}`
                              : "已暂时停用（保留参数）"}
                          </div>
                        </div>

                        <div onClick={(e) => e.stopPropagation()}>
                          <Switch
                            checked={item.step.enabled}
                            aria-label={`启用或停用 ${meta.label}`}
                            onCheckedChange={(en) =>
                              setItems((prev) =>
                                prev.map((x) =>
                                  x.uid === item.uid
                                    ? { ...x, step: { ...x.step, enabled: en } }
                                    : x
                                )
                              )
                            }
                          />
                        </div>
                      </Reorder.Item>
                    );
                  })}
                </Reorder.Group>
              )}
            </div>

            <Separator className="my-3" />

            <div className="flex items-center gap-2">
              <Button
                size="sm"
                variant="outline"
                disabled={selectedIndex <= 0}
                onClick={() => moveSelected(-1)}
              >
                <ArrowUp className="h-3.5 w-3.5" />
                上移
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={selectedIndex < 0 || selectedIndex >= items.length - 1}
                onClick={() => moveSelected(1)}
              >
                <ArrowDown className="h-3.5 w-3.5" />
                下移
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={!selectedItem}
                onClick={duplicateSelected}
              >
                <Copy className="h-3.5 w-3.5" />
                复制
              </Button>
              <div className="flex-1" />
              <Button
                size="sm"
                variant="destructive"
                disabled={!selectedItem}
                onClick={removeSelected}
              >
                <Trash2 className="h-3.5 w-3.5" />
                移除
              </Button>
            </div>
          </div>

          {/* Right Column: Parameter Inspector */}
          <div className="col-span-5 flex min-h-0 flex-col overflow-y-auto bg-[#0e141d]/60 p-4">
            <AnimatePresence mode="wait">
              {selectedItem ? (
                <motion.div
                  key={selectedItem.uid}
                  initial={{ opacity: 0, x: 8 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: -6 }}
                  transition={{ duration: 0.14 }}
                  className="flex flex-col gap-4"
                >
                  {(() => {
                    const s = selectedItem.step;
                    const meta = EFFECT_META[s.kind];
                    return (
                      <>
                        <div className="rounded-xl border border-border bg-secondary/50 p-3">
                          <div className="font-mono-num text-[11px] text-primary">{meta.id}</div>
                          <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
                            {meta.description}
                          </p>
                        </div>

                        {meta.scalable ? (
                          <div className="flex flex-col gap-3">
                            <div className="space-y-1.5">
                              <Label>输出尺寸策略</Label>
                              <div className="grid grid-cols-2 gap-1.5">
                                {SCALE_LABELS.map((label, idx) => (
                                  <Button
                                    key={label}
                                    size="sm"
                                    variant={s.scalingType === idx ? "secondary" : "outline"}
                                    onClick={() =>
                                      updateSelected((cur) => ({
                                        ...cur,
                                        scalingType: idx,
                                        x: idx === 2 ? targetSize.width : 1,
                                        y: idx === 2 ? targetSize.height : 1,
                                      }))
                                    }
                                    className={`justify-start text-xs ${
                                      s.scalingType === idx
                                        ? "border-primary/48 bg-primary/15 text-[#c8fdec]"
                                        : ""
                                    }`}
                                  >
                                    {label}
                                  </Button>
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
                                  onChange={(v) => updateSelected((cur) => ({ ...cur, x: v }))}
                                />
                                <NumericField
                                  label={s.scalingType === 2 ? "高度 (px)" : "纵向倍率"}
                                  value={s.y}
                                  min={s.scalingType === 2 ? 1 : 0.01}
                                  max={s.scalingType === 2 ? 16384 : 32}
                                  step={s.scalingType === 2 ? 1 : 0.05}
                                  onChange={(v) => updateSelected((cur) => ({ ...cur, y: v }))}
                                />
                              </div>
                            )}
                          </div>
                        ) : (
                          <div className="rounded-lg border border-border/70 bg-white/[0.02] px-3 py-2 text-xs text-muted-foreground">
                            {meta.isDouble
                              ? "固定将上一步宽高放大为 2 倍（Pixel Shuffle）。"
                              : "保持上一步的分辨率不变。"}
                          </div>
                        )}

                        {meta.specs.length > 0 && (
                          <div className="flex flex-col gap-3">
                            <Label>滤镜参数</Label>
                            {meta.specs.map((spec) => {
                              const val = getParamVal(s, spec);
                              return (
                                <div key={spec.key} className="flex flex-col gap-1">
                                  <div className="flex items-center justify-between text-xs">
                                    <span className="text-foreground/90">{spec.label}</span>
                                    <Input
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
                                      className="h-6 w-20 px-1.5 text-right font-mono-num text-[11.5px] text-primary"
                                    />
                                  </div>
                                  <Slider
                                    value={[val]}
                                    min={spec.min}
                                    max={spec.max}
                                    step={spec.step ?? 0.01}
                                    aria-label={spec.label}
                                    onValueChange={([v]) =>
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
                          className="self-start text-xs"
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
                  className="flex h-full items-center justify-center text-xs text-muted-foreground"
                >
                  选择左侧步骤以调整参数与尺寸策略
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </div>

        {/* Footer Telemetry & Actions */}
        <div className="flex flex-col gap-2.5 border-t border-border bg-[#0d121a]/95 px-5 py-3.5">
          <div className="flex items-center justify-between gap-4 text-xs">
            <div className="flex min-w-0 items-center gap-1.5 overflow-x-auto font-mono-num text-[11.5px] text-primary">
              <span className="shrink-0 text-muted-foreground">尺寸预估</span>
              {estimate.sizes.map((sz, i) => (
                <span key={i} className="flex shrink-0 items-center gap-1.5">
                  {i > 0 && <span className="text-muted-foreground/60">→</span>}
                  <span>
                    {sz.width}×{sz.height}
                  </span>
                </span>
              ))}
              {estimate.overflow && (
                <span className="flex shrink-0 items-center gap-1 text-destructive">
                  <AlertTriangle className="h-3.5 w-3.5" />
                  尺寸过大，请减小倍率
                </span>
              )}
            </div>

            <div className="flex shrink-0 items-center gap-2">
              <div className="h-1.5 w-24 overflow-hidden rounded-full bg-white/10">
                <div
                  className={`h-full rounded-full transition-all duration-300 ${
                    estimate.overflow || vramRatio > 85
                      ? "bg-destructive"
                      : vramRatio > 55
                        ? "bg-[#f3c16c]"
                        : "bg-primary"
                  }`}
                  style={{ width: `${vramRatio}%` }}
                />
              </div>
              <span className="font-mono-num text-[11px] text-muted-foreground">
                {Math.round(estimate.vramMb)} / 768 MiB
              </span>
            </div>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-[11.5px] text-muted-foreground">
              拖动左侧卡片排序 · 取消开关可保留参数并暂时停用
            </span>
            <div className="flex items-center gap-2">
              <Button variant="ghost" onClick={onCancel}>
                取消
              </Button>
              <Button
                variant="default"
                disabled={!name.trim() || estimate.overflow}
                onClick={handleSave}
              >
                {liveMode ? "保存并热更新映窗" : "保存方案"}
              </Button>
            </div>
          </div>
        </div>
      </DialogContent>
    </Dialog>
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
    <div className="space-y-1">
      <Label className="text-[11.5px]">{label}</Label>
      <Input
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
        className="h-8 px-2.5 font-mono-num text-xs"
      />
    </div>
  );
}
