import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronDown } from "lucide-react";
import { clsx } from "clsx";

export interface SelectOption {
  value: string | number;
  label: string;
  hint?: string;
}

interface SelectProps {
  value: string | number;
  options: SelectOption[];
  onChange: (value: string) => void;
  ariaLabel?: string;
  className?: string;
  triggerClassName?: string;
}

export function Select({
  value,
  options,
  onChange,
  ariaLabel,
  className,
  triggerClassName,
}: SelectProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const selected = options.find((o) => String(o.value) === String(value));

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  return (
    <div ref={rootRef} className={clsx("relative", className)}>
      <button
        type="button"
        role="combobox"
        aria-expanded={open}
        aria-label={ariaLabel}
        onClick={() => setOpen((o) => !o)}
        className={clsx(
          "flex h-9 w-full items-center justify-between gap-2 rounded-xl border border-white/12 bg-[#0f151e] px-3 text-left text-[13px] font-medium text-[#eaf3fa] transition-colors hover:border-[#8ee8ca]/35 focus:border-[#8ee8ca]/55 focus:outline-none cursor-pointer",
          open && "border-[#8ee8ca]/55 bg-[#121a26]",
          triggerClassName
        )}
      >
        <span className="truncate">{selected?.label ?? ""}</span>
        <ChevronDown
          className={clsx(
            "h-4 w-4 shrink-0 text-[#889cb2] transition-transform duration-200",
            open && "rotate-180 text-[#8ee8ca]"
          )}
        />
      </button>

      <AnimatePresence>
        {open && (
          <motion.div
            role="listbox"
            initial={{ opacity: 0, y: -4, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.98 }}
            transition={{ type: "spring", stiffness: 520, damping: 34 }}
            className="absolute right-0 left-0 z-50 mt-1.5 max-h-64 overflow-y-auto rounded-xl border border-[#8ee8ca]/24 bg-[#121924]/98 p-1 shadow-[0_20px_48px_-10px_rgba(0,0,0,0.85)] backdrop-blur-xl"
          >
            {options.map((opt) => {
              const isSelected = String(opt.value) === String(value);
              return (
                <button
                  key={String(opt.value)}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onClick={() => {
                    onChange(String(opt.value));
                    setOpen(false);
                  }}
                  className={clsx(
                    "flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[12.5px] transition-colors cursor-pointer",
                    isSelected
                      ? "bg-[#8ee8ca]/16 font-medium text-[#c8fdec]"
                      : "text-[#cfdce8] hover:bg-white/[0.06] hover:text-[#eef7f4]"
                  )}
                >
                  <div className="min-w-0 flex-1 truncate">
                    <span>{opt.label}</span>
                    {opt.hint && (
                      <span className="ml-2 font-mono-num text-[11px] text-[#7a8ea4]">
                        {opt.hint}
                      </span>
                    )}
                  </div>
                  {isSelected && <Check className="h-3.5 w-3.5 shrink-0 text-[#8ee8ca]" />}
                </button>
              );
            })}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
