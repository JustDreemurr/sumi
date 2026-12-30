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
  Search,
  Sparkles,
  Trash2,
  X,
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
import { Separator } from "@/components/ui/separator";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import {
  computeStepOutput,
  createStep,
  EFFECT_CATEGORIES,
  EFFECT_META,
  estimateChainLocal,
  getParamVal,
  SCALE_LABELS,
  type EffectCategory,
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

function categoryBadgeVariant(cat: EffectCategory): "emerald" | "sky" | "amber" | "secondary" {
  if (cat === "vn_neural" || cat === "anime4k" || cat === "classic_neural") return "emerald";
  if (cat === "spatial_sr" || cat === "resample") return "sky";
  if (cat === "sharpen") return "amber";
  return "secondary";
}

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
  const [pickerOpen, setPickerOpen] = useState(false);
  const [activeCategory, setActiveCategory] = useState<EffectCategory | "all">("all");
  const [query, setQuery] = useState("");

  useEffect(() => {
    if (!open) return;
    setName(initialProfile.name);
    const keyed = initialProfile.steps.map((s) => ({
      uid: nextUid(),
      step: { ...s, params: { ...s.params } },
    }));
    setItems(keyed);
    setSelectedUid(keyed[0]?.uid ?? null);
    setPickerOpen(false);
    setQuery("");
    setActiveCategory("all");
  }, [open, initialProfile]);

  const filteredEffects = useMemo(() => {
    const q = query.trim().toLowerCase();
    return EFFECT_META.filter((m) => {
      if (activeCategory !== "all" && m.category !== activeCategory) return false;
      if (!q) return true;
      return (
        m.label.toLowerCase().includes(q) ||
        m.id.toLowerCase().includes(q) ||
        m.description.toLowerCase().includes(q) ||
        m.tag.toLowerCase().includes(q)
      );
    });
  }, [activeCategory, query]);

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

  const addEffectByKind = (kind: number) => {
    const newItem: KeyedStep = { uid: nextUid(), step: createStep(kind) };
    setItems((prev) => [...prev, newItem]);
    setSelectedUid(newItem.uid);
    setPickerOpen(false);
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
      <DialogContent className="flex h-[min(680px,92vh)] w-[min(980px,95vw)] flex-col overflow-hidden p-0">
        <DialogTitle className="sr-only">编辑滤镜顺序</DialogTitle>
        <DialogDescription className="sr-only">
          调整滤镜执行顺序、尺寸策略与着色器参数
        </DialogDescription>

        {/* Header */}
        <div className="flex items-center gap-3 border-b border-border px-5 py-3 pr-12">
          <Label htmlFor="sumi-profile-name" className="shrink-0">
            方案名称
          </Label>
          <Input
            id="sumi-profile-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="输入方案名称"
            className="max-w-[320px] font-medium"
          />
          <Badge variant="secondary" className="font-mono-num text-[10.5px]">
            {EFFECT_META.length} 款内置滤镜
          </Badge>
          {liveMode && (
            <Badge variant="emerald">
              <Sparkles className="h-3 w-3" />
              F7 实时热更新
            </Badge>
          )}
        </div>

        {/* Body */}
        <div className="grid min-h-0 flex-1 grid-cols-12 divide-x divide-border">
          {/* Left: Step List + Expandable Categorized Filter Picker */}
          <div className="col-span-7 flex min-h-0 flex-col p-4">
            <div className="mb-3 flex items-center justify-between gap-2">
              <div className="text-xs font-medium text-muted-foreground">
                {pickerOpen
                  ? "选择要加入管线的 Magpie / 新兴 VN 超分滤镜"
                  : `当前管线 · ${items.length} 步`}
              </div>
              <Button
                size="sm"
                variant={pickerOpen ? "outline" : "default"}
                onClick={() => setPickerOpen((v) => !v)}
              >
                {pickerOpen ? (
                  <>
                    <X className="h-3.5 w-3.5" />
                    返回步骤列表
                  </>
                ) : (
                  <>
                    <Plus className="h-3.5 w-3.5" />
                    添加滤镜
                  </>
                )}
              </Button>
            </div>

            <AnimatePresence mode="wait" initial={false}>
              {pickerOpen ? (
                <motion.div
                  key="filter-picker"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -4 }}
                  transition={{ duration: 0.14 }}
                  className="flex min-h-0 flex-1 flex-col gap-2.5"
                >
                  {/* Search */}
                  <div className="relative">
                    <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
                    <Input
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      placeholder="搜索 ArtCNN / CuNNy2 / k7 / FSR / Deband / Jinc / xBRZ..."
                      className="h-8 pl-8 pr-8 text-xs"
                      autoFocus
                    />
                    {query && (
                      <button
                        type="button"
                        onClick={() => setQuery("")}
                        className="absolute top-1/2 right-2 -translate-y-1/2 text-muted-foreground hover:text-foreground cursor-pointer"
                        aria-label="清空搜索"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>

                  {/* Category Tabs */}
                  <div className="flex flex-wrap gap-1">
                    <button
                      type="button"
                      onClick={() => setActiveCategory("all")}
                      className={`rounded-md px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer ${
                        activeCategory === "all"
                          ? "bg-primary text-primary-foreground"
                          : "bg-secondary/70 text-muted-foreground hover:bg-secondary hover:text-foreground"
                      }`}
                    >
                      全部 ({EFFECT_META.length})
                    </button>
                    {EFFECT_CATEGORIES.map((cat) => (
                      <button
                        key={cat.id}
                        type="button"
                        onClick={() => setActiveCategory(cat.id)}
                        className={`rounded-md px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer ${
                          activeCategory === cat.id
                            ? "bg-primary text-primary-foreground"
                            : "bg-secondary/70 text-muted-foreground hover:bg-secondary hover:text-foreground"
                        }`}
                      >
                        {cat.label}
                      </button>
                    ))}
                  </div>

                  {/* Filtered Effect List */}
                  <div className="min-h-0 flex-1 overflow-y-auto pr-1">
                    {filteredEffects.length === 0 ? (
                      <div className="flex h-36 items-center justify-center text-xs text-muted-foreground">
                        未找到匹配的滤镜
                      </div>
                    ) : (
                      <div className="flex flex-col gap-1.5">
                        {filteredEffects.map((m) => (
                          <button
                            key={m.kind}
                            type="button"
                            onClick={() => addEffectByKind(m.kind)}
                            className="group flex items-start justify-between gap-2.5 rounded-lg border border-border bg-background px-3 py-2 text-left transition-colors hover:border-foreground/30 hover:bg-accent/60 cursor-pointer"
                          >
                            <div className="min-w-0 flex-1">
                              <div className="flex items-center gap-2">
                                <span className="truncate text-[12.5px] font-medium">
                                  {m.label}
                                </span>
                                <Badge
                                  variant={categoryBadgeVariant(m.category)}
                                  className="shrink-0 px-1.5 py-0 font-mono-num text-[9.5px]"
                                >
                                  {m.tag}
                                </Badge>
                              </div>
                              <p className="mt-0.5 line-clamp-2 text-[11px] leading-relaxed text-muted-foreground">
                                {m.description}
                              </p>
                            </div>
                            <span className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-border bg-muted/50 text-muted-foreground transition-colors group-hover:bg-primary group-hover:text-primary-foreground">
                              <Plus className="h-3.5 w-3.5" />
                            </span>
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                </motion.div>
              ) : (
                <motion.div
                  key="step-list"
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  exit={{ opacity: 0 }}
                  transition={{ duration: 0.12 }}
                  className="min-h-0 flex-1 overflow-y-auto pr-1"
                >
                  {items.length === 0 ? (
                    <div className="flex h-full flex-col items-center justify-center rounded-lg border border-dashed border-border bg-muted/25 p-6 text-center">
                      <p className="text-sm font-medium">空滤镜链</p>
                      <p className="mt-1 text-xs text-muted-foreground">
                        空列表将直接显示原图，点击上方「添加滤镜」编排着色器流水线。
                      </p>
                    </div>
                  ) : (
                    <Reorder.Group
                      axis="y"
                      values={items}
                      onReorder={setItems}
                      className="flex flex-col gap-1.5"
                    >
                      {items.map((item, idx) => {
                        const meta = EFFECT_META[item.step.kind] ?? EFFECT_META[0];
                        const isSelected = item.uid === selectedUid;
                        const dims = stepDimensions[idx];
                        return (
                          <Reorder.Item
                            key={item.uid}
                            value={item}
                            onClick={() => setSelectedUid(item.uid)}
                            whileDrag={{
                              scale: 1.015,
                              boxShadow: "0 12px 28px -8px rgba(0,0,0,0.45)",
                              zIndex: 20,
                            }}
                            className={`flex items-center gap-2.5 rounded-lg border px-3 py-2 transition-colors cursor-grab active:cursor-grabbing ${
                              isSelected
                                ? "border-foreground/35 bg-accent"
                                : "border-border bg-background hover:bg-muted/40"
                            } ${!item.step.enabled ? "opacity-55" : ""}`}
                          >
                            <GripVertical className="h-4 w-4 shrink-0 text-muted-foreground/60" />
                            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded bg-secondary font-mono-num text-[11px] text-muted-foreground">
                              {idx + 1}
                            </span>

                            <div className="min-w-0 flex-1">
                              <div className="flex items-center gap-2">
                                <span className="truncate text-[13px] font-medium">
                                  {meta.label}
                                </span>
                                <Badge
                                  variant={categoryBadgeVariant(meta.category)}
                                  className="shrink-0 px-1.5 py-0 font-mono-num text-[9.5px]"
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
                </motion.div>
              )}
            </AnimatePresence>

            <Separator className="my-3" />

            <div className="flex items-center gap-2">
              <Button
                size="sm"
                variant="outline"
                disabled={pickerOpen || selectedIndex <= 0}
                onClick={() => moveSelected(-1)}
              >
                <ArrowUp className="h-3.5 w-3.5" />
                上移
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={pickerOpen || selectedIndex < 0 || selectedIndex >= items.length - 1}
                onClick={() => moveSelected(1)}
              >
                <ArrowDown className="h-3.5 w-3.5" />
                下移
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={pickerOpen || !selectedItem}
                onClick={duplicateSelected}
              >
                <Copy className="h-3.5 w-3.5" />
                复制
              </Button>
              <div className="flex-1" />
              <Button
                size="sm"
                variant="destructive"
                disabled={pickerOpen || !selectedItem}
                onClick={removeSelected}
              >
                <Trash2 className="h-3.5 w-3.5" />
                移除
              </Button>
            </div>
          </div>

          {/* Right: Inspector */}
          <div className="col-span-5 flex min-h-0 flex-col overflow-y-auto bg-muted/20 p-4">
            <AnimatePresence mode="wait">
              {selectedItem ? (
                <motion.div
                  key={selectedItem.uid}
                  initial={{ opacity: 0, x: 6 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: -4 }}
                  transition={{ duration: 0.14 }}
                  className="flex flex-col gap-4"
                >
                  {(() => {
                    const s = selectedItem.step;
                    const meta = EFFECT_META[s.kind] ?? EFFECT_META[0];
                    return (
                      <>
                        <div className="rounded-lg border border-border bg-background p-3">
                          <div className="flex items-center justify-between gap-2">
                            <span className="truncate font-mono-num text-[11px] font-medium">
                              {meta.id}
                            </span>
                            <Badge
                              variant={categoryBadgeVariant(meta.category)}
                              className="shrink-0 font-mono-num text-[9.5px]"
                            >
                              {meta.tag}
                            </Badge>
                          </div>
                          <p className="mt-1.5 text-xs leading-relaxed text-muted-foreground">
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
                                    variant={s.scalingType === idx ? "default" : "outline"}
                                    onClick={() =>
                                      updateSelected((cur) => ({
                                        ...cur,
                                        scalingType: idx,
                                        x: idx === 2 ? targetSize.width : 1,
                                        y: idx === 2 ? targetSize.height : 1,
                                      }))
                                    }
                                    className="justify-start text-xs"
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
                          <div className="rounded-md border border-border bg-background/60 px-3 py-2 text-xs text-muted-foreground">
                            {meta.isDouble
                              ? "固定将上一步宽高放大为 2 倍（如需精准贴合屏幕分辨率，可在后面追加 SSimDownscaler 或 Lanczos）。"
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
                                    <span>{spec.label}</span>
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
                                      className="h-6 w-20 px-1.5 text-right font-mono-num text-[11.5px]"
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
                <div className="flex h-full items-center justify-center text-xs text-muted-foreground">
                  选择左侧步骤以调整参数与尺寸策略
                </div>
              )}
            </AnimatePresence>
          </div>
        </div>

        {/* Footer */}
        <div className="flex flex-col gap-2.5 border-t border-border bg-muted/25 px-5 py-3">
          <div className="flex items-center justify-between gap-4 text-xs">
            <div className="flex min-w-0 items-center gap-1.5 overflow-x-auto font-mono-num text-[11.5px]">
              <span className="shrink-0 text-muted-foreground">尺寸预估</span>
              {estimate.sizes.map((sz, i) => (
                <span key={i} className="flex shrink-0 items-center gap-1.5">
                  {i > 0 && <span className="text-muted-foreground">→</span>}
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
              <div className="h-1.5 w-24 overflow-hidden rounded-full bg-secondary">
                <div
                  className={`h-full rounded-full transition-all duration-300 ${
                    estimate.overflow || vramRatio > 85
                      ? "bg-destructive"
                      : vramRatio > 55
                        ? "bg-amber-500"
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
              拖动左侧卡片排序 · 兼容 Magpie JSON 方案导入导出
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
